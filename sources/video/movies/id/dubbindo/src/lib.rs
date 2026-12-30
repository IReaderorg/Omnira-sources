// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for Cs-Karma/Dubbindo.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_regional_video::{media, players};
use omnira_source_sdk::templates::playback::Links;
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hasher};

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.id.dubbindo";
    const KEY: &'static str = "dubbindo";
    const NAME: &'static str = "Dubbindo";
    const LANG: &'static str = "id";
    const BASE: &'static str = "https://www.dubbindo.site";
    const INFO: &'static str =
        "Cari video drama dan pilih kualitas MP4 yang tersedia di pemutar publik.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Video terbaru"),
        ("trending", "Video populer"),
        ("top", "Video teratas"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let url = format!("{}/videos/{section}?page_id={n}", Self::BASE);
        cards(&url, n, "div.container div.col-md-3")
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        let page = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        let url = web::query(&format!("{}/{page}search", Self::BASE), "keyword", q)?;
        cards(&url, n, "div.col-md-12")
    }
    fn kind(path: &str) -> Result<&'static str> {
        if matches!(path.split('/').next(), Some("search" | "page" | "videos")) {
            return Err(Failure::InvalidResponse);
        }
        Ok("movie")
    }
    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("div.watch-video-description p", ""),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                ("video", "poster"),
            ],
            Some("div.video-published a"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        web::film::<Self>(path, &Self::details(path, html)?.title)
    }
    fn resolve(page: &str, html: &str, links: &mut Links) -> Result<()> {
        let scope = players::page_scope(html)?;
        const BLOCKED: &str = concat!(
            ".locked,[data-locked],[data-requires-login],[data-requires-auth],",
            "[data-premium],[data-protected],[data-encrypted],[data-private],[data-drm],[data-cookie],",
            "[data-headers],[data-license],[data-token],[data-key],[hidden]"
        );
        let blocked = format!(":is({BLOCKED}) :is(video,script), :is(video,script):is({BLOCKED})");
        if !web::rows(html, &blocked, &[("", "src")], 1)?.is_empty() {
            return Err(Failure::Unavailable);
        }
        // Never combine an unrelated script with the selected HTML5 player.
        if !web::rows(html, "video", &[("", "src")], 1)?.is_empty() {
            return web::html5(page, html, Self::NAME, "video", links);
        }
        let scripts = web::rows(html, "script:not([src]):not([nonce])", &[("", "")], 128)?;
        let mut configs = Vec::new();
        for script in &scripts {
            let Some(text) =
                web::field(script, 0).filter(|s| s.len() <= 192 * 1024 && s.contains(".mp4"))
            else {
                continue;
            };
            if let Ok(value) = serde_json::from_str::<Value>(text)
                && ["sources", "file", "src", "source"]
                    .iter()
                    .any(|key| value.get(key).is_some())
            {
                configs.push(value);
            }
        }
        if !configs.is_empty() {
            let [config] = configs.as_slice() else {
                return Err(Failure::Stale);
            };
            return configured(config, links);
        }
        if scripts.iter().any(|row| {
            web::field(row, 0).is_some_and(|v| v.contains("sources") && v.contains(".mp4"))
        }) {
            for track in players::tracks(Self::BASE, Self::NAME, players::Layout::Jw, scope, html)?
            {
                links.add(track)?;
            }
            return Ok(());
        }
        files(&scripts, links)
    }
}
fn cards(url: &str, n: u32, selector: &str) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let next = !web::rows(
        &html,
        &format!(
            ".pagination a[href*='page_id={}'], .pagination a[href*='/page/{}/'], a[rel=next]",
            n + 1,
            n + 1
        ),
        &[("", "href")],
        32,
    )?
    .is_empty();
    web::catalog::<Registration>(
        &html,
        selector,
        &[
            ("a", "href"),
            ("h4", ""),
            ("img", "data-src"),
            ("img", "alt"),
            ("img", "src"),
        ],
        next,
    )
}
fn allowed(row: &Value) -> bool {
    row.as_object().is_some_and(|fields| {
        fields.iter().all(|(key, value)| match key.as_str() {
            "sources" | "tracks" | "file" | "src" | "source" | "type" | "kind" | "language"
            | "srclang" | "label" | "quality" | "height" | "default" | "poster" | "image"
            | "title" | "controls" => true,
            "drm" | "locked" | "premium" | "requiresLogin" | "requiresAuth" | "protected"
            | "isPreview" | "isTrailer" => value == false || value.is_null(),
            _ => false,
        })
    })
}

fn public_file(raw: &str) -> bool {
    raw.starts_with("https://")
        && !raw.contains(['?', '%', '#'])
        && players::public_hint(raw)
        && !raw.split('/').any(|s| matches!(s, "." | ".."))
}

fn file_url(row: &Value) -> Option<&str> {
    let mut fields = ["file", "src", "source"]
        .into_iter()
        .filter_map(|k| row.get(k));
    let url = fields.next()?.as_str()?;
    (fields.next().is_none() && public_file(url)).then_some(url)
}

fn language(row: &Value) -> Option<&str> {
    let lang = row["language"]
        .as_str()
        .or_else(|| row["srclang"].as_str())?;
    match lang.to_ascii_lowercase().as_str() {
        "indonesia" | "indonesian" | "bahasa indonesia" => Some("id"),
        "english" => Some("en"),
        _ => media::language(lang)
            .filter(|s| s.len() == 2 && s.bytes().all(|c| c.is_ascii_alphabetic())),
    }
}

fn identity(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(url.as_bytes());
    format!("{:016x}", hasher.finish())
}

fn configured(config: &Value, links: &mut Links) -> Result<()> {
    if !allowed(config) {
        return Err(Failure::Unavailable);
    }
    let sources = match config.get("sources") {
        None => std::slice::from_ref(config),
        Some(Value::Array(rows)) if rows.len() <= 32 && file_url(config).is_none() => {
            rows.as_slice()
        }
        _ => return Err(Failure::InvalidResponse),
    };
    let cues = match config.get("tracks") {
        None => &[][..],
        Some(Value::Array(rows)) if rows.len() <= 32 => rows.as_slice(),
        _ => return Err(Failure::InvalidResponse),
    };
    let blocked: BTreeSet<_> = sources
        .iter()
        .chain(cues)
        .filter(|row| !allowed(row))
        .filter_map(file_url)
        .collect();
    let mut seen = BTreeSet::new();
    for row in sources {
        let Some(url) = file_url(row).filter(|s| s.ends_with(".mp4") && !blocked.contains(s))
        else {
            continue;
        };
        if !allowed(row) || row.get("kind").is_some_and(|v| v != "video") {
            continue;
        }
        let label = row["label"].as_str().unwrap_or_default();
        if !players::public_hint(label) {
            continue;
        }
        let mut hints = [&row["quality"], &row["height"], &row["label"]]
            .into_iter()
            .filter_map(|v| {
                let n = v
                    .as_str()
                    .and_then(|v| v.parse::<u32>().ok())
                    .or_else(|| v.as_u64()?.try_into().ok());
                n.and_then(|n| media::quality(&format!("{n}p")))
                    .or_else(|| v.as_str().and_then(media::quality))
            })
            .chain(media::quality(omnira_regional_video::episode::filename(
                url,
            )));
        let height = hints.next();
        if hints.any(|h| Some(h) != height) {
            continue;
        }
        if let Some(track) = media::video(
            url,
            row["type"].as_str(),
            Registration::NAME,
            height,
            None,
            language(row),
            &identity(url),
        ) && seen.insert(url)
        {
            links.add(track)?;
        }
    }
    if seen.is_empty() {
        return Err(Failure::Unavailable);
    }
    for row in cues {
        if !allowed(row) || !matches!(row["kind"].as_str(), Some("subtitles" | "captions")) {
            continue;
        }
        if let Some(url) = file_url(row).filter(|s| !blocked.contains(s))
            && let Some(lang) = language(row)
            && let Some(mut track) = media::caption(url, lang, row["type"].as_str())
            && seen.insert(url)
        {
            track.key.push_str(&format!(":{}", identity(url)));
            links.add(track)?;
        }
    }
    Ok(())
}

fn files(scripts: &[web::Row], links: &mut Links) -> Result<()> {
    let mut sources = BTreeSet::new();
    for row in scripts {
        let Some(script) = web::field(row, 0) else {
            continue;
        };
        if !script.contains(".mp4") {
            continue;
        }
        let lower = script.to_ascii_lowercase();
        if [
            "advertising",
            "trailer",
            "preroll",
            "vasttag",
            "encrypted",
            "licenseurl",
            "drm",
            "license",
            "headers",
            "cookie",
            "referer",
            "premium",
            "protected",
            "private",
            "locked",
            "requireslogin",
            "requiresauth",
            "preview",
            "token",
        ]
        .iter()
        .any(|word| lower.contains(word))
        {
            continue;
        }
        // Match quoted public player file fields only. Never evaluate a script.
        let mut urls = BTreeSet::new();
        for (i, _) in script.match_indices("https://") {
            let prefix = script[..i].trim_end();
            let Some(quote) = prefix
                .chars()
                .next_back()
                .filter(|c| matches!(c, '"' | '\''))
            else {
                continue;
            };
            let Some(key) = prefix[..prefix.len() - 1].trim_end().strip_suffix(':') else {
                continue;
            };
            let key = key.trim_end().trim_end_matches(['"', '\'']);
            let field = key
                .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or_default();
            if !matches!(field, "src" | "file" | "source") {
                continue;
            }
            let Some((url, _)) = script[i..].split_once(quote) else {
                continue;
            };
            if public_file(url) && url.ends_with(".mp4") {
                urls.insert(url);
            }
            if urls.len() > 32 {
                return Err(Failure::InvalidResponse);
            }
        }
        if urls.is_empty() {
            continue;
        }
        if !sources.is_empty() && sources != urls {
            return Err(Failure::Stale);
        }
        sources = urls;
    }
    for uri in sources {
        let quality = media::quality(uri);
        if let Some(track) = media::video(
            uri,
            Some("video/mp4"),
            Registration::NAME,
            quality,
            None,
            None,
            &identity(uri),
        ) {
            links.add(track)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted_rows_are_not_file_candidates() {
        assert!(file_url(&serde_json::json!({"file":"https://cdn.example.test/a.mp4","src":"https://cdn.example.test/b.mp4"})).is_none());
        assert!(!allowed(&serde_json::json!({"headers":{"Name":"opaque"}})));
        assert!(!public_file("https://cdn.example.test/private/a.mp4"));
        assert!(!public_file("https://cdn.example.test/a.mp4?query"));
        assert_ne!(
            identity("https://cdn.example.test/a.mp4"),
            identity("https://cdn.example.test/b.mp4")
        );
    }
    #[test]
    fn accepts_only_player_files_in_one_group() {
        let row = |s: &str| vec![Some(s.to_owned())];
        let mut links = Links::default();
        files(&[
            row("preview = 'https://ads.example.test/preroll.mp4'"),
            row(r#"[{file:"https://cdn.example.test/work_720p.mp4"},{"src":"https://cdn.example.test/work_1080p.mp4"}]"#)
        ],&mut links).expect("files");
        let segment = links
            .segment(
                omnira_source_sdk::templates::media::Edition::movie(),
                "video",
            )
            .expect("media");
        assert_eq!(segment.tracks.len(), 2);
        assert!(
            files(
                &[
                    row("{file:'https://one.example.test/work.mp4'}"),
                    row("{file:'https://two.example.test/other.mp4'}")
                ],
                &mut Links::default()
            )
            .is_err()
        );
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
