// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/comicgrast. See NOTICE.
const SITE: &str = "https://novema.jp";
const ORIGINS: &[&str] = &["https://novema.jp"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Comic Grast";
const ID: &str = "org.omnira.ja.comicgrast";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "コミックグラストの掲載作品を検索。公開中で画像処理の不要なエピソードのみ対応。";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
