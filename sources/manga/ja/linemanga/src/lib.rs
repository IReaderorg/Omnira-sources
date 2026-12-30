// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/linemanga. See NOTICE.
const SITE: &str = "https://manga.line.me";
const ORIGINS: &[&str] = &["https://manga.line.me"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Line Manga";
const ID: &str = "org.omnira.ja.linemanga";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "LINEマンガのランキング、曜日別・ジャンル別連載と無料の通常画像。日本国内向け。";
const MATURE: bool = true;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader<provider::Line>);
