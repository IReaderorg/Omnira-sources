// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
#[path = "../../../../series/bn/dflixseries/src/dflix.rs"]
mod dflix;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
mod direct;
use dflix::{details, identify, index, kind, list, resolve};
use omnira_cloud_video::renditions;
#[path = "../../../../series/bn/dflixseries/src/regional.rs"]
mod regional;
omnira_source_sdk::export_extended_source!(regional::Video<5>);

const LINKS: Option<catalog::Links> = Some(resolve);
const ID: &str = "org.omnira.bn.dflixmovies";
const PROVIDER: &str = "dflixmovies";
const NAME: &str = "Dflix Movies";
const LANG: &str = "bn";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://movies.discoveryftp.net"];
const DESCRIPTION: &str = "Browse and search Dflix movies. Only public HTTPS media is offered, subject to network availability and destination approval.";

const SERIES: bool = false;
const SECTIONS: &[(&str, &str)] = &[
    ("bangla", "Bangla"),
    ("english", "English"),
    ("hindi", "Hindi"),
    ("tamil", "Tamil"),
    ("animation", "Animation"),
    ("others", "Others"),
];
