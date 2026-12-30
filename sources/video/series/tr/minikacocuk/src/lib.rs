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
mod minika;
use omnira_cloud_video::renditions;
omnira_source_sdk::export_extended_source!(catalog::Video<3>);

const ID: &str = "org.omnira.tr.minikacocuk";
const PROVIDER: &str = "minikacocuk";
const NAME: &str = "Minika Çocuk";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.minikacocuk.com.tr"];
const DESCRIPTION: &str = "Minika Çocuk programları ve Web TV bölümleri.";

const LINKS: Option<catalog::Links> = Some(archive::resolve);
const GO: bool = false;
const SECTIONS: &[(&str, &str)] = &[("webtv", "Web TV"), ("programlar", "Programlar")];
use archive::index;
use minika::{cards, details, episodes, identify, list, streams};
fn kind(_: &str) -> &'static str {
    "series"
}
