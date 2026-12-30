// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../showtv/src/archive.rs"]
mod archive;
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
pub mod direct;
#[path = "../../showtv/src/lineup.rs"]
mod lineup;
#[path = "../../showtv/src/media.rs"]
mod media;
use lineup::{cards, episodes};
use omnira_cloud_video::renditions;
omnira_source_sdk::export_extended_source!(catalog::Video<3>);

const ID: &str = "org.omnira.tr.kanald";
const PROVIDER: &str = "kanald";
const NAME: &str = "Kanal D";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.kanald.com.tr"];
const DESCRIPTION: &str = "Kanal D dizileri, programları ve arşivdeki tam bölümler.";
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
    ("series", "Diziler"),
    ("archive", "Arşiv Diziler"),
    ("shows", "Programlar"),
];
const REQUIRE_IMAGE: bool = true;
const SELECT: &str = "a[href]:not(header a):not(nav a):not(.sm-new-container a)";
const TITLE: &[usize] = &[2, 3, 1];
const EP: &str = "a[href*='/bolumler/']";
const SUFFIX: &str = "";
const CDN: &str = "https://kanaldvod.duhnet.tv";

fn identify(key: &str) -> Result<&str, Failure> {
    if !direct::slug(key, 112)
        || matches!(
            key,
            "diziler" | "programlar" | "yayin-akisi" | "canli-yayin" | "haber" | "arama"
        )
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(key)
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    let urls = match search {
        Some(_) => vec![
            "/diziler".into(),
            "/diziler/arsiv".into(),
            "/programlar".into(),
        ],
        None => vec![
            match section {
                "series" => "/diziler",
                "archive" => "/diziler/arsiv",
                "shows" => "/programlar",
                _ => return Err(Failure::Unsupported),
            }
            .into(),
        ],
    };
    archive::listing(urls, search, true)
}

fn episode_no(work: &str, p: &str) -> Option<u32> {
    let (series, slug) = p.split_once("/bolumler/")?;
    if series != work || slug.contains('/') {
        return None;
    }
    let (head, tail) = slug.split_once("-bolum")?;
    if !tail.is_empty() && !tail.starts_with('-') {
        return None;
    }
    archive::number(head.rsplit('-').next()?)
}

fn streams(html: &str) -> Result<Vec<Value>, Failure> {
    for setting in media::literals(html).split("MediaCdnDomainUrl").skip(1) {
        let supplied = setting
            .trim_start_matches(['"', '\'', ' ', ':', '\n', '\t'])
            .split(['"', '\'', ' ', '\n'])
            .next()
            .unwrap_or_default()
            .trim_end_matches('/');
        if supplied != CDN {
            return Err(Failure::Permission);
        }
    }
    media::public_video(
        html,
        media::Player {
            base: Some(CDN),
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
    fn exact_series_and_public_vod_location() {
        assert_eq!(
            episode_no("example", "example/bolumler/example-12-bolum"),
            Some(12)
        );
        assert_eq!(
            episode_no("example", "other/bolumler/example-12-bolum"),
            None
        );
        assert!(identify("programlar").is_err());
        assert!(episode_no("example", "example/bolumler/12-bolumler").is_none());
        let html = r#"MediaCdnDomainUrl: "https://kanaldvod.duhnet.tv/", "contentUrl":"S11/HLS_VOD/example/index.m3u8""#;
        assert_eq!(
            streams(html).unwrap()[0]["url"],
            format!("{CDN}/S11/HLS_VOD/example/index.m3u8")
        );
        assert_eq!(
            streams(&html.replace(CDN, "https://unknown.example.test")).err(),
            Some(Failure::Permission)
        );
    }
}
