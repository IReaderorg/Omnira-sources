// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/kodansha at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.kodansha";
const NAME: &str = "Kodansha";
const LANG: &str = "en";
const SITE: &str = "https://kodansha.us";
const BASE: &str = "https://kodansha.us";
const SLUG: &str = "kodansha";
const ORIGINS: &[&str] = &[SITE, "https://production.api.azuki.co"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Kodansha · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API:&str="https://production.api.azuki.co";
const PREFIX:&str="series";
const IDENT:&str="slug";
const TITLE:&str="name";
const COVER:&str="image";
const POPULAR:&str="popular";
const LATEST_ORDER:&str="recent_series";
const DEFAULT_ORDER:&str="popular";

#[path = "../../../../../templates/mihon_english/public.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
