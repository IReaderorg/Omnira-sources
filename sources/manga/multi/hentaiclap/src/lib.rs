// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/all/hentaiclap and lib-multisrc/galleryadults.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.multi.hentaiclap";
const NAME: &str = "HentaiClap";
const LANG: &str = "multi";
const SITE: &str = "https://hentaiclap.com";
const BASE: &str = "https://hentaiclap.com";
const SLUG: &str = "hentaiclap";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "HentaiClap · multi · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const PREFIX: &str = "gallery";
const READER: &str = "read";
const DETAIL: &str = ".gallery_top";
const CARDS: &str = "div.thumb";
const TITLE: &str = "h2";
const FLAG: &str = ".g_flg a";
const NEXT: &str = ".pagination li.active + li:not(.disabled), a[rel='next']";
const LINK: &str = ".inner_thumb a";
const COVER: &str = ".gt_cover img";
const THUMB: &str = ".inner_thumb img";
const PREVIEW: &str = ".gallery_thumb";
const COUNT: &str = "load_pages";
const SERVER: &str = "server_id";
const SERVER_PREFIX: &str = "m";
const DIR: &str = "image_dir";
const LOAD_ID: &str = "gallery_id";
const SEARCH_KEY: &str = "key";
const SECTION: &str = "ul:has(> .ri_txt)";
const VALUE: &str = "a";
const LIMITED_LATEST: bool = true;
const LANGUAGES: &[&str] = &[
    "english", "japanese", "spanish", "french", "korean", "german", "russian", "all",
];

#[path = "../../../../../templates/mihon_galleryadults/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
