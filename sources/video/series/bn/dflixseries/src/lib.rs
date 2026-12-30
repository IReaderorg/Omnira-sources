// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
mod dflix;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
mod direct;
use dflix::{details, identify, index, kind, list, resolve};
use omnira_cloud_video::renditions;
mod regional;
omnira_source_sdk::export_extended_source!(regional::Video<5>);

const LINKS: Option<catalog::Links> = Some(resolve);
const ID: &str = "org.omnira.bn.dflixseries";
const PROVIDER: &str = "dflixseries";
const NAME: &str = "Dflix Series";
const LANG: &str = "bn";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://movies.discoveryftp.net"];
const DESCRIPTION: &str = "Search and browse Dflix series by season. Only public HTTPS episodes are offered, subject to network availability and destination approval.";

const SERIES: bool = true;
const SECTIONS: &[(&str, &str)] = &[
    ("foreign", "English"),
    ("bangla", "Bangla"),
    ("hindi", "Hindi"),
    ("south", "South"),
    ("animation", "Animation"),
    ("dubbed", "Dubbed"),
];
