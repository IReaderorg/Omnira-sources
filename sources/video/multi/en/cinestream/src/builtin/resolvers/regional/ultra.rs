// SPDX-License-Identifier: GPL-3.0-or-later
//! CineStream 13903aa1 invoke4khdhub. The fixed public site and file-title
//! selectors also appear in raghav 78d90157, JustPlaySites.FourKhdHubSite.
//! No domain registry, encrypted jump URLs or redirect expansion.
use super::super::{film::Choices, get};
use super::{
    Failure, ImdbTarget, Row, Scope, Site, coordinate, direct, heading, imdb, normalized, preview,
    rows, split_title, steps,
};
use omnira_source_sdk::simple::encode_query_component;
use serde_json::json;

pub(super) const SITE: Site = Site {
    key: "4khdhub",
    name: "4KHDHub",
    origin: "https://4khdhub.lol",
};

fn search_hit(title: &str, entries: &[Row]) -> Result<String, Failure> {
    let (name, year) = split_title(title).ok_or(Failure::Permission)?;
    let plain = normalized(&format!("{name} {year}")).ok_or(Failure::Permission)?;
    let mut result = None;
    for row in entries {
        let [Some(text), Some(href)] = row.as_slice() else {
            continue;
        };
        if text.len() > 512
            || preview(text)
            || direct::excluded(text)
            || heading(title, text, None).is_none()
                && normalized(text).as_deref() != Some(plain.as_str())
        {
            continue;
        }
        let link = steps::landing(SITE, href)?;
        if result.as_ref().is_some_and(|existing| *existing != link) {
            return Err(Failure::Unavailable);
        }
        result = Some(link);
    }
    result.ok_or(Failure::Unavailable)
}

// Accept a complete S02E03 or S02x03 marker only. The regional scope
// checker additionally rejects a range, pack, preview or second episode.
fn scoped(label: &str, slot: Option<(u32, u32)>) -> bool {
    if label.is_empty() || label.len() > 512 || label.chars().any(char::is_control) {
        return false;
    }
    let mut exact = false;
    let mut normalized = String::with_capacity(label.len());
    for token in label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
    {
        let word = token.to_ascii_lowercase();
        if let Some((s, e)) = word
            .strip_prefix('s')
            .and_then(|v| v.split_once(['e', 'x']))
            && s.starts_with(|c: char| c.is_ascii_digit())
        {
            let Some(pair) = coordinate(s).zip(coordinate(e)) else {
                return false;
            };
            if Some(pair) != slot || exact {
                return false;
            }
            exact = true;
            normalized.push_str(&format!("s{s}e{e}"));
        } else {
            normalized.push_str(&word);
        }
        normalized.push(' ');
    }
    let scope = match slot {
        None => Scope::Film,
        Some((s, e)) if exact => Scope::Episode(s, e),
        Some(_) => return false,
    };
    !direct::excluded(label) && scope.permits(&normalized, "")
}

fn choices(slot: Option<(u32, u32)>, items: &[Row]) -> Result<Choices, Failure> {
    let mut heading = None;
    let mut choices = Choices::default();
    for row in items {
        let [href, name, label] = row.as_slice() else {
            continue;
        };
        let Some(href) = href else {
            // Every card, including a malformed one, terminates its predecessor.
            heading = name.as_deref().filter(|v| scoped(v, slot));
            continue;
        };
        let Some(title) = heading else { continue };
        let text = label.as_deref().unwrap_or_default();
        let scope = slot.map_or(Scope::Film, |(s, e)| Scope::Episode(s, e));
        if text.len() > 128 || href.len() > 512 || !scope.permits(text, href) {
            continue;
        }
        let Some(player) = crate::csx_file_players::proposed(href) else {
            continue;
        };
        if !matches!(player.label.as_str(), "HubCloud" | "HubDrive") {
            continue;
        }
        let (lang, edition) = direct::audio(title);
        choices.offer(
            player,
            &[&json!({"quality": title, "lang": lang, "edition": edition})],
        );
    }
    choices.finish(false)
}

pub(super) fn resolve(target: &ImdbTarget<'_>, title: &str) -> Result<Choices, Failure> {
    let (name, _) = split_title(title).ok_or(Failure::Permission)?;
    if title.len() > 256
        || preview(name)
        || direct::excluded(name)
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control)
        || !name.chars().any(char::is_alphanumeric)
    {
        return Err(Failure::Permission);
    }
    let search = format!("{}/?s={}", SITE.origin, encode_query_component(name));
    let results = rows(
        &get(&search)?,
        "div.card-grid > a[href]:not([onclick])",
        &[("div.movie-card-content", ""), ("", "href")],
    )?;
    let page = get(&search_hit(title, &results)?)?;
    imdb(
        target.imdb,
        &rows(&page, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?,
    )?;
    let (container, head, anchors) = if target.episode.is_some() {
        (
            "div.episode-download-item",
            ".episode-file-title",
            "div.episode-links > a",
        )
    } else {
        ("div.download-item", "div.file-title", "a")
    };
    let selector = format!(
        "{container}:not([href]), {container} {anchors}{}",
        steps::CLEAR
    );
    let items = rows(&page, &selector, &[("", "href"), (head, ""), ("", "")])?;
    choices(target.episode, &items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_year_and_unique_local_title_are_required() {
        let card = |name: &str, href: &str| vec![Some(name.to_owned()), Some(href.to_owned())];
        let selected = card("River (2023)", "/river/");
        let wrong = card("River (2024)", "/other/");
        let extra = card("River West (2023)", "/other/");
        let title = "River (2023)";
        assert_eq!(
            search_hit(title, &[wrong, extra, selected.clone()]).unwrap(),
            format!("{}/river/", SITE.origin)
        );
        assert!(search_hit(title, &[selected, card("River 2023", "/ambiguous/")]).is_err());
        assert!(search_hit(title, &[card("River 2023", "https://other.example.org/x/")]).is_err());
    }

    #[test]
    fn episode_identity_is_never_inferred_from_a_player_name() {
        for wrong in [
            "S02E30",
            "S01E03",
            "Ep03",
            "S02E03-04",
            "S02x03 S02E03",
            "S02E03 pack",
            "S02E03 trailer",
        ] {
            assert!(!scoped(wrong, Some((2, 3))), "{wrong}");
        }
        assert!(scoped("River S02X03 1080p", Some((2, 3))));
        assert!(!scoped("River S02X03 1080p", None));
        let head = |s: &str| vec![None, Some(s.to_owned()), None];
        let file = |s: &str| vec![Some(s.to_owned()), None, Some("Mirror".into())];
        let found = choices(
            Some((2, 3)),
            &[
                head("River S02E03 720p Hindi Dubbed"),
                file("https://hubcloud.mov/file/River03"),
                file("https://hubdrive.pics/River03/"),
                file("https://hubcloud.mov.invalid/file/Other"),
                file("https://gdflix.io/file/Other"),
                file("https://hubcloud.mov/file/Other?id=7"),
                vec![None, None, None],
                file("https://hubcloud.mov/file/Other"),
                head("River S02E30"),
                file("https://hubcloud.mov/file/River30"),
            ],
        )
        .unwrap();
        assert!(!found.direct);
        assert_eq!(found.tracks.len(), 2);
        assert!(
            found
                .tracks
                .iter()
                .all(|t| t.language.as_deref() == Some("hi") && t.url.is_none())
        );
    }
}
