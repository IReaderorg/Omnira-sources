// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/inkora at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.inkora";
const NAME: &str = "Inkora";
const LANG: &str = "en";
const SITE: &str = "https://inkora.spacely.tech";
const BASE: &str = "https://inkora.spacely.tech";
const SLUG: &str = "inkora";
const ORIGINS: &[&str] = &[SITE, "https://api.spacely.tech"];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Inkora · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const API:&str="https://api.spacely.tech/manhwa/index";
const PREFIX:&str="title";
const IDENT:&str="id";
const TITLE:&str="title";
const COVER:&str="image";
const POPULAR:&str="follows";
const LATEST_ORDER:&str="";
const DEFAULT_ORDER:&str="follows";

#[path = "../../../../../templates/mihon_english/public.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
