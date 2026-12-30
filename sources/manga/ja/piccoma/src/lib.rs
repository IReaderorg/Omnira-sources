// SPDX-License-Identifier: GPL-3.0-or-later
//! Adapted from Keiyoushi src/ja/piccoma. See NOTICE.
const SITE: &str = "https://piccoma.com";
const ORIGINS: &[&str] = &["https://piccoma.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Piccoma";
const ID: &str = "org.omnira.ja.piccoma";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "ピッコマのマンガとSMARTOON。公開エピソードと試し読みのうち、通常画像のみ対応。";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
