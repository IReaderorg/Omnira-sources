// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/comicmeteor. See NOTICE.
const SITE: &str = "https://kirapo.jp";
const ORIGINS: &[&str] = &["https://kirapo.jp"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Kiraboshi";
const ID: &str = "org.omnira.ja.comicmeteor";
const KIND: &str = "manga";
const DESCRIPTION: &str = "きら星の公開エピソード。通常画像のみ。作品名の検索とレーベル・ジャンル・カテゴリの選択に対応。";
const MATURE: bool = true;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_ptimg/plain.rs"]
mod plain;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
