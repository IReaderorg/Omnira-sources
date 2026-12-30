// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/vi/tuitruyen and lib-multisrc/bfang. See NOTICE.
const SITE: &str = "https://tuitruyen.top";
const ORIGINS: &[&str] = &["https://tuitruyen.top"];
const LANGUAGE: &str = "vi";
const NAME: &str = "TuiTruyen";
const ID: &str = "org.omnira.vi.tuitruyen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "TuiTruyen · Truyện tranh công khai";
const MATURE: bool = false;
const LATEST: bool = true;
const MIRROR: Option<&str> = None;

#[path = "../../../../../templates/mihon_bfang/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
