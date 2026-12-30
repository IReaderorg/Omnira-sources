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
#[path = "../../minikacocuk/src/minika.rs"]
mod minika;
use omnira_cloud_video::renditions;
omnira_source_sdk::export_extended_source!(catalog::Video<3>);

const ID: &str = "org.omnira.tr.minikago";
const PROVIDER: &str = "minikago";
const NAME: &str = "MinikaGO";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.minikago.com.tr"];
const DESCRIPTION: &str = "MinikaGO Web TV çizgi dizi bölümleri.";

const LINKS: Option<catalog::Links> = Some(archive::resolve);
const GO: bool = true;
const SECTIONS: &[(&str, &str)] = &[("webtv", "Web TV")];
use archive::index;
use minika::{cards, details, episodes, identify, list, streams};
fn kind(_: &str) -> &'static str {
    "series"
}
