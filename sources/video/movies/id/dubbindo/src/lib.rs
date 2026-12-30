// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for Cs-Karma/Dubbindo.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::media;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::templates::playback::Links;
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use std::collections::BTreeSet;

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
            ],
            Some("div.video-published a"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        web::film::<Self>(path, &Self::details(path, html)?.title)
    }
    fn resolve(_: &str, html: &str, links: &mut Links) -> Result<()> {
        let scripts = web::rows(html, "script:not([src])", &[("", "")], 128)?;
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
        &[("a", "href"), ("h4", ""), ("img", "src")],
        next,
    )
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
            "drm:",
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
            if url.len() <= 4096 && url.ends_with(".mp4") && !url.contains('?') {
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
    let mut unique = BTreeSet::new();
    for uri in sources {
        let quality = media::quality(uri);
        if !unique.insert(quality) {
            return Err(Failure::InvalidResponse);
        }
        if let Some(track) = media::video(
            uri,
            Some("video/mp4"),
            Registration::NAME,
            quality,
            None,
            None,
            "",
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

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
