// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/mangaparkpublisher. See NOTICE.
const SITE: &str = "https://manga-park.com";
const ORIGINS: &[&str] = &["https://manga-park.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Manga-Park";
const ID: &str = "org.omnira.ja.mangaparkpublisher";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "マンガParkのランキングと曜日連載。無料表示があり、配信画像の加工が不要な話のみ対応。";
const MATURE: bool = true;
const LATEST: bool = true;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
