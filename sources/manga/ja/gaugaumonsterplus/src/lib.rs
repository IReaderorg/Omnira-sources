// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/gaugaumonsterplus. See NOTICE.
const SITE: &str = "https://gaugau.futabanet.jp";
const ORIGINS: &[&str] = &["https://gaugau.futabanet.jp"];
const LANGUAGE: &str = "ja";
const NAME: &str = "がうがうモンスター＋";
const ID: &str = "org.omnira.ja.gaugaumonsterplus";
const KIND: &str = "manga";
const DESCRIPTION: &str = "がうがうモンスター＋の公開マンガ。直接配信される通常画像のみ対応。";
const MATURE: bool = true;
const LATEST: bool = false;

#[path = "../../../../../templates/mihon_ptimg/plain.rs"]
mod plain;
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
