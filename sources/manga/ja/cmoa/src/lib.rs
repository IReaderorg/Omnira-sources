// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/cmoa. See NOTICE.
const SITE: &str = "https://www.cmoa.jp";
const ORIGINS: &[&str] = &["https://www.cmoa.jp"];
const LANGUAGE: &str = "ja";
const NAME: &str = "C'moA";
const ID: &str = "org.omnira.ja.cmoa";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "コミックシーモア。無料巻と立ち読みで、通常画像として配信されるマンガのみ対応。";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_ptimg/plain.rs"]
mod plain;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
