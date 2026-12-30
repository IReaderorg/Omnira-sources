// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
mod archive;
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
pub mod direct;
mod lineup;
mod media;
use lineup::{cards, episodes};
use omnira_cloud_video::renditions;

omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const ID: &str = "org.omnira.tr.showtv";
const PROVIDER: &str = "showtv";
const NAME: &str = "Show TV";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.showtv.com.tr"];
const DESCRIPTION: &str = "Show TV dizileri, programları ve arşivdeki tam bölümler.";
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
    ("archive", "Arşivdeki Diziler"),
    ("aksiyon", "Aksiyon"),
    ("dram", "Dram"),
    ("komedi", "Komedi"),
    ("romantik", "Romantik"),
    ("shows", "Programlar"),
    ("past-shows", "Arşivdeki Programlar"),
];
const REQUIRE_IMAGE: bool = false;
const SELECT: &str = "a[href*='/dizi/tanitim/'],a[href*='/programlar/tanitim/']";
const TITLE: &[usize] = &[1, 2, 3];
const EP: &str = "a[href*='/tum_bolumler/']";
const SUFFIX: &str = "";

fn identify(key: &str) -> Result<&str, Failure> {
    let (area, slug) = key
        .split_once("/tanitim/")
        .ok_or(Failure::InvalidResponse)?;
    if !matches!(area, "dizi" | "programlar")
        || slug.is_empty()
        || slug.split('/').count() > 2
        || path(&format!("/{key}")) != Some(key)
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(key)
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    let url = match search {
        Some(q) => format!(
            "/arama?ara={}",
            omnira_source_sdk::simple::encode_query_component(q)
        ),
        None => match section {
            "series" => "/diziler".into(),
            "archive" => "/diziler/arsivdeki-diziler".into(),
            "shows" => "/programlar".into(),
            "past-shows" => "/programlar/arsivdeki-programlar".into(),
            _ => format!("/diziler/{section}"),
        },
    };
    archive::listing(vec![url], search, false)
}

fn episode_no(key: &str, p: &str) -> Option<u32> {
    let (area, entry) = p.split_once("/tum_bolumler/")?;
    if area != key.split_once('/')?.0 {
        return None;
    }
    let show = key.split_once("/tanitim/")?.1.split('/').next()?;
    let slug = entry.split('/').next()?;
    // Unprefixed "bolum-N" routes also occur. When the episode slug
    // names a programme, the slug must match this series exactly.
    let tail = slug
        .strip_prefix(show)
        .and_then(|s| s.strip_prefix('-'))
        .unwrap_or(slug);
    if let Some(number) = tail.strip_prefix("bolum-") {
        return archive::number(number.split('-').next()?);
    }
    let (number, suffix) = tail.split_once("-bolum")?;
    if !suffix.is_empty() && !suffix.starts_with('-') {
        return None;
    }
    archive::number(number)
}

fn streams(html: &str) -> Result<Vec<Value>, Failure> {
    media::public_video(
        html,
        media::Player {
            prefer_hls: true,
            ..Default::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_full_episodes_in_the_selected_area() {
        let key = "dizi/tanitim/example/1234";
        assert!(identify(key).is_ok());
        assert_eq!(
            episode_no(key, "dizi/tum_bolumler/example-3-bolum/15"),
            Some(3)
        );
        assert_eq!(episode_no(key, "dizi/tum_bolumler/bolum-3"), Some(3));
        assert!(episode_no(key, "programlar/tum_bolumler/bolum-3").is_none());
        assert!(episode_no(key, "dizi/tum_bolumler/other-3-bolum/11").is_none());
        assert_eq!(
            episode_no(key, "dizi/tum_bolumler/example-bolum-3/11"),
            Some(3)
        );
        assert!(identify("dizi/tanitim/example?redirect=bad").is_err());
        assert!(identify("dizi/fragman/example").is_err());
    }
}
