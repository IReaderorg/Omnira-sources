// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/nicovideoseiga. See NOTICE.
const SITE: &str = "https://sp.manga.nicovideo.jp";
const ORIGINS: &[&str] = &[
    "https://sp.manga.nicovideo.jp",
    "https://api.nicomanga.jp",
    "https://deliver.cdn.nicomanga.jp",
];
const LANGUAGE: &str = "ja";
const NAME: &str = "Nicovideo Seiga";
const ID: &str = "org.omnira.ja.nicovideoseiga";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "ニコニコ漫画。ランキング、キーワード検索、無料配信中の通常画像のみ対応。";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
