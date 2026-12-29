// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/teamshadowi at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.teamshadowi";
const NAME: &str = "Team Shadowi";
const LANG: &str = "en";
const SITE: &str = "https://www.teamshadowi.org";
const BASE: &str = "https://www.teamshadowi.org";
const SLUG: &str = "teamshadowi";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Team Shadowi · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX:&str="series";
const IDENT:&str="slug";
const COVER:&str="thumbnail_url";
const POPULAR:&str="rating";
const RECENT:&str="created";
const HAS_RELATED:bool=false;

#[path = "../../../../../templates/mihon_english/next.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
