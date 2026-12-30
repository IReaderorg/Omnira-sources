// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/ohtawebcomic. See NOTICE.
const SITE: &str = "https://webcomic.ohtabooks.com";
const ORIGINS: &[&str] = &["https://webcomic.ohtabooks.com", "https://www.yondemill.jp"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Ohta Web Comic";
const ID: &str = "org.omnira.ja.ohtawebcomic";
const KIND: &str = "manga";
const DESCRIPTION: &str = "Ohta Web Comic 掲載作品とバックナンバー。公開された通常画像のみ対応。";
const MATURE: bool = true;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_ptimg/plain.rs"]
mod plain;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
