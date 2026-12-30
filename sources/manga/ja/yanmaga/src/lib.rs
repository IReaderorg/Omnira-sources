// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/yanmaga. See NOTICE.
const SITE: &str = "https://yanmaga.jp";
const ORIGINS: &[&str] = &["https://yanmaga.jp"];
const LANGUAGE: &str = "ja";
const NAME: &str = "ヤンマガ（マンガ）";
const ID: &str = "org.omnira.ja.yanmaga";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ヤンマガのマンガ作品。レンタルやログイン不要の通常画像のみ対応。";
const MATURE: bool = true;
const LATEST: bool = true;

#[path = "../../../../../templates/mihon_ptimg/plain.rs"]
mod plain;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
