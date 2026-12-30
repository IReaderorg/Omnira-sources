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

const ID: &str = "org.omnira.tr.atv";
const PROVIDER: &str = "atv";
const NAME: &str = "atv";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.atv.com.tr"];
const DESCRIPTION: &str = "atv dizileri ve klasik dizilerin yayınlanan bölümleri.";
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

const SECTIONS: &[(&str, &str)] = &[("series", "Diziler"), ("classics", "Klasik Diziler")];
const SELECT: &str = "a[href]";
const TITLE: &[usize] = &[3, 2, 1];
const EP: &str = "a[href*='-bolum/izle']";
const SUFFIX: &str = "/bolumler";

fn identify(key: &str) -> Result<&str, Failure> {
    if !direct::slug(key, 112)
        || matches!(
            key,
            "diziler"
                | "eski-diziler"
                | "klasik-diziler"
                | "programlar"
                | "canli-yayin"
                | "yayin-akisi"
                | "haberler"
                | "a2tv"
                | "adblock"
                | "rss-bilgi"
                | "bize-ulasin"
                | "gizlilik-bildirimi"
                | "veri-politikasi"
                | "uydu-frekanslari"
                | "site-haritasi"
                | "kunye"
                | "reklam"
                | "iletisim"
                | "arama"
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
    // Match the series catalogs directly. Site-wide search also returns
    // clips and promotional videos which are not full episodes.
    let urls = match search {
        Some(_) => vec!["/diziler".into(), "/klasik-diziler".into()],
        None => vec![
            match section {
                "series" => "/diziler",
                "classics" => "/klasik-diziler",
                _ => return Err(Failure::Unsupported),
            }
            .into(),
        ],
    };
    archive::listing(urls, search, true)
}

fn episode_no(work: &str, p: &str) -> Option<u32> {
    let (series, slug) = p.split_once('/')?;
    if series != work {
        return None;
    }
    archive::number(slug.strip_suffix("-bolum/izle")?)
}

fn streams(html: &str) -> Result<Vec<Value>, Failure> {
    media::public_video(
        html,
        media::Player {
            hosts: &["atv-vod.ercdn.net", "erbvr.com", "h-cdn.com"],
            ..Default::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn series_and_vod_hosts_are_exact() {
        assert_eq!(episode_no("example", "example/3-bolum/izle"), Some(3));
        assert_eq!(episode_no("example", "other/3-bolum/izle"), None);
        assert_eq!(
            episode_no("example", "example/3-bolum/ozelvideo/izle"),
            None
        );
        assert_eq!(streams(r#"["https://atv-vod.ercdn.net/720p.mp4","https://atv-vod.ercdn.net.evil.test/a.mp4"]"#).unwrap().len(),1);
    }
}
