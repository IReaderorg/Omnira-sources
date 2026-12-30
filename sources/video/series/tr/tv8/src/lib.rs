// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../showtv/src/archive.rs"]
mod archive;
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
pub mod direct;
#[path = "../../showtv/src/media.rs"]
mod media;
use omnira_cloud_video::renditions;

omnira_source_sdk::export_extended_source!(catalog::Video<3>);

const ID: &str = "org.omnira.tr.tv8";
const PROVIDER: &str = "tv8";
const NAME: &str = "TV8";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.tv8.com.tr"];
const DESCRIPTION: &str = "TV8 programları, dizileri ve yarışmalarının numaralı tam bölümleri.";
const LINKS: Option<catalog::Links> = Some(archive::resolve);
use archive::{Episode, card, details, episode, index, path, rows, value};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookItem, BookPage},
};
use serde_json::Value;
fn kind(_: &str) -> &'static str {
    "series"
}

const SECTIONS: &[(&str, &str)] = &[
    ("programlar", "Programlar"),
    ("diziler", "Diziler"),
    ("yarismalar", "Yarışmalar"),
];

fn identify(key: &str) -> Result<&str, Failure> {
    if !direct::slug(key, 96)
        || matches!(
            key,
            "programlar" | "diziler" | "yarismalar" | "canli-yayin" | "yayin-akisi"
        )
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(key)
}

fn cards(body: &str) -> Result<Vec<BookItem>, Failure> {
    let entries = archive::card_rows(
        body,
        "article.now-program-thumb,article.now-thumb,a[data-title][href],a[data-image][href]",
        &[
            ("a[href]", "href"),
            ("", "href"),
            (".now-thumb-prog,.now-thumb-title,.now-thumb-desc a", ""),
            ("", "data-title"),
            ("img", "alt"),
            ("a", "aria-label"),
            ("", "data-image"),
            ("", "title"),
            ("", ""),
        ],
    )?;
    Ok(entries
        .iter()
        .filter_map(|(row, image)| {
            let link = value(row, &[0, 1])?;
            card(
                path(&link)?,
                value(row, &[2, 3, 4, 5, 7, 8])?,
                value(row, &[6])
                    .and_then(|s| {
                        if s.starts_with('/') || s.contains(':') {
                            archive::poster(&s)
                        } else {
                            archive::poster(&format!("/{s}"))
                        }
                    })
                    .or_else(|| image.clone()),
            )
        })
        .collect())
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    let urls = if search.is_some() {
        SECTIONS.iter().map(|(p, _)| format!("/{p}")).collect()
    } else {
        vec![format!("/{section}")]
    };
    archive::listing(urls, search, true)
}

// News, promotional clips and trailers share the video suffix. Require a
// numbered full episode belonging to the show rather than any video card.
fn coordinates(key: &str, raw: &str, label: &str) -> Option<(u32, u32)> {
    let p = path(raw.strip_suffix("-video.htm")?)?;
    if p.split_once('/')?.0 != key || archive::preview(label) {
        return None;
    }
    let label = label.to_lowercase();
    let title_number = label.split_once("bölüm").and_then(|(s, _)| {
        archive::number(s.trim_end_matches([' ', '.']).split_whitespace().last()?)
    });
    let slug_number = p
        .rsplit('/')
        .next()?
        .split_once("-bolum")
        .and_then(|(start, _)| archive::number(start.rsplit('-').next()?));
    if let (Some(a), Some(b)) = (title_number, slug_number)
        && a != b
    {
        return None;
    }
    let season = label
        .split_once("sezon")
        .and_then(|(s, _)| {
            archive::number(s.trim_end_matches([' ', '.']).split_whitespace().last()?)
        })
        .unwrap_or(1);
    Some((season, title_number.or(slug_number)?))
}

fn episodes(key: &str) -> Result<Vec<Episode>, Failure> {
    let body = catalog::get(&format!("{}/{key}", ORIGINS[0]))?;
    // The card and its nested link describe one episode. The link often
    // omits the season, so merging the two adds a phantom season-one item.
    for selector in [
        "article.now-thumb",
        "a[href*='-video.htm']:not([data-notif-id]):not(.now-notif-item)",
    ] {
        let entries = rows(
            &body,
            selector,
            &[
                ("a[href*='-video.htm']", "href"),
                ("", "href"),
                (".now-thumb-desc a", ""),
                ("a[href*='-video.htm']", "aria-label"),
                ("", "aria-label"),
                ("img", "alt"),
                ("", ""),
            ],
        )?;
        let items: Vec<_> = entries
            .iter()
            .filter_map(|row| {
                let href = value(row, &[0, 1])?;
                let label = value(row, &[2, 3, 4, 5, 6])?;
                let (season, n) = coordinates(key, &href, &label)?;
                episode(&href, Some(label), season, n)
            })
            .collect();
        if !items.is_empty() {
            return Ok(items);
        }
    }
    Ok(vec![])
}

fn streams(html: &str) -> Result<Vec<Value>, Failure> {
    media::public_video(
        html,
        media::Player {
            extension: Some(".m3u8"),
            prefer_hls: true,
            ..Default::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifies_numbered_videos_and_refuses_cross_program_clips() {
        let item = "/show/full-4-bolum-123-video.htm";
        assert_eq!(
            coordinates("show", item, "Şov 2. Sezon 4. Bölüm"),
            Some((2, 4))
        );
        assert_eq!(coordinates("other", item, "4. Bölüm"), None);
        assert_eq!(coordinates("show", item, "4. Bölüm Fragmanı"), None);
        assert_eq!(coordinates("show", item, "5. Bölüm"), None);
    }
}
