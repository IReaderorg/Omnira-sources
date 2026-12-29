//! Source-owned presentation choices from Keiyoushi RubyComics,
//! HentaiTecaNet, MangaDistrict and TaurusFansub (Apache-2.0).
use super::*;
use omnira_source_sdk::{
    capabilities::PREFERENCES,
    host::settings,
    preferences::{Choice, Field, Schema},
};
use std::collections::{BTreeMap, BTreeSet};

const DEDUPLICATE: &str = "pref_deduplicate_chapters";
const HIDE_UPLOADS: &str = "pref_hide_reuploads";
const HIDE_SCHEDULED: &str = "removePremiumChapters";
const QUALITY: &str = "IMG_RES";
const CLEAN: &str = "REMOVE_TITLE_VERSION";
const SKIP_CATALOG: &str = "NO_REMOVE_TITLE_BROWSING";

fn switch(key: &str, label: &str, default: bool) -> Field {
    Field {
        key: key.into(),
        label: label.into(),
        kind: "switch".into(),
        defaults: vec![default.to_string()],
        ..Field::default()
    }
}

pub fn schema(site: &Site) -> Option<Schema> {
    let items = match site.provider() {
        "rubycomics" => vec![switch(
            DEDUPLICATE,
            "Hide RAW, SPOILER and duplicate chapters",
            false,
        )],
        "hentaitecanet" => vec![switch(HIDE_UPLOADS, "Ocultar reenvios", false)],
        "taurusfansub" => vec![switch(
            HIDE_SCHEDULED,
            "Ocultar capítulos programados",
            true,
        )],
        "mangadistrict" => vec![
            Field {
                key: QUALITY.into(),
                label: "Image quality".into(),
                kind: "choice".into(),
                defaults: vec!["all".into()],
                choices: [
                    ("all", "All"),
                    ("high", "High quality"),
                    ("full", "Full quality"),
                ]
                .into_iter()
                .map(|(key, label)| Choice {
                    key: key.into(),
                    label: label.into(),
                })
                .collect(),
                ..Field::default()
            },
            switch(CLEAN, "Remove version tags from titles", false),
            Field {
                when: Some(omnira_source_sdk::preferences::Condition {
                    key: CLEAN.into(),
                    equals: "true".into(),
                }),
                ..switch(
                    SKIP_CATALOG,
                    "Keep original titles in search and browsing",
                    false,
                )
            },
        ],
        _ => return None,
    };
    Some(Schema { version: 1, items })
}

fn setting(key: &str) -> Option<String> {
    if PREFERENCES.supported() {
        settings::get(key)
    } else {
        None
    }
}

pub fn hide_scheduled(site: &Site) -> bool {
    site.provider() == "taurusfansub" && setting(HIDE_SCHEDULED).as_deref() != Some("false")
}

pub fn clean_titles(site: &Site, browsing: bool) -> bool {
    site.provider() == "mangadistrict"
        && setting(CLEAN).as_deref() == Some("true")
        && (!browsing || setting(SKIP_CATALOG).as_deref() != Some("true"))
}

pub fn strip_version(input: &str) -> String {
    const PAIRS: &[(char, char)] = &[
        ('(', ')'),
        ('{', '}'),
        ('[', ']'),
        ('«', '»'),
        ('〘', '〙'),
        ('「', '」'),
        ('『', '』'),
        ('≪', '≫'),
        ('﹛', '﹜'),
        ('〖', '〗'),
        ('𖤍', '𖤍'),
        ('《', '》'),
        ('⌜', '⌝'),
        ('⟨', '⟩'),
    ];
    let mut title = input.trim();
    for _ in 0..32 {
        let old = title;
        if let Some((prefix, suffix)) = title.rsplit_once('/')
            && suffix.trim().eq_ignore_ascii_case("official")
        {
            title = prefix.trim();
        }
        for &(open, close) in PAIRS {
            if let Some(inner) = title.strip_prefix(open)
                && let Some((tag, rest)) = inner.split_once(close)
                && !tag.contains(open)
            {
                title = rest.trim();
            }
            if let Some(inner) = title.strip_suffix(close)
                && let Some((rest, tag)) = inner.rsplit_once(open)
                && !tag.contains(close)
            {
                title = rest.trim();
            }
        }
        if title == old || title.is_empty() {
            break;
        }
    }
    if title.is_empty() {
        input.to_owned()
    } else {
        title.to_owned()
    }
}

fn is_reupload(key: &str) -> bool {
    key.trim_end_matches('/')
        .rsplit_once('_')
        .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

fn originals(rows: &mut Vec<ChapterItem>) {
    let mut positions: BTreeMap<String, usize> = BTreeMap::new();
    let mut selected: Vec<ChapterItem> = Vec::new();
    for row in rows.drain(..) {
        if let Some(&index) = positions.get(&row.title) {
            if is_reupload(&selected[index].key) && !is_reupload(&row.key) {
                selected[index] = row;
            }
        } else {
            positions.insert(row.title.clone(), selected.len());
            selected.push(row);
        }
    }
    *rows = selected;
}

fn without_previews(rows: &mut Vec<ChapterItem>) {
    let mut seen = BTreeSet::new();
    rows.retain(|c| {
        !c.title
            .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
            .any(|word| matches!(word, "SPOILER" | "RAW"))
            && seen.insert(c.title.clone())
    });
}

pub fn chapters(site: &Site, rows: &mut Vec<ChapterItem>) {
    match site.provider() {
        "rubycomics" if setting(DEDUPLICATE).as_deref() == Some("true") => without_previews(rows),
        "hentaitecanet" if setting(HIDE_UPLOADS).as_deref() == Some("true") => originals(rows),
        "mangadistrict" => match setting(QUALITY).as_deref() {
            Some("high") => rows.retain(|row| !row.key.contains("/v2-full-quality")),
            Some("full") => rows.retain(|row| !row.key.contains("/v1-high-quality")),
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: &str, title: &str) -> ChapterItem {
        ChapterItem {
            key: key.into(),
            title: title.into(),
            number: None,
            date_upload: None,
        }
    }

    #[test]
    fn upload_preference_keeps_first_group_order_and_only_replaces_copies() {
        let mut list = vec![
            row("a_2/", "One"),
            row("b_3/", "Two"),
            row("a/", "One"),
            row("c/", "One"),
        ];
        originals(&mut list);
        assert_eq!(list, [row("a/", "One"), row("b_3/", "Two")]);
    }

    #[test]
    fn preview_words_are_not_substrings() {
        let mut list = vec![
            row("a", "1 RAW"),
            row("b", "DRAW"),
            row("c", "DRAW"),
            row("d", "[SPOILER] 2"),
        ];
        without_previews(&mut list);
        assert_eq!(list, [row("b", "DRAW")]);
        assert_eq!(
            strip_version("[EN] Trial (Part 1) Road / Official"),
            "Trial (Part 1) Road"
        );
    }
}
