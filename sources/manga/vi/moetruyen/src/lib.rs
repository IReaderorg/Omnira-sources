// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/vi/moetruyen and lib-multisrc/bfang. See NOTICE.
const SITE: &str = "https://moetruyen.net";
const ORIGINS: &[&str] = &["https://moetruyen.net"];
const LANGUAGE: &str = "vi";
const NAME: &str = "MoeTruyen";
const ID: &str = "org.omnira.vi.moetruyen";
const KIND: &str = "manga";
const DESCRIPTION: &str = "MoeTruyen · Truyện tranh công khai";
const MATURE: bool = true;
const LATEST: bool = true;
const MIRROR: Option<&str> = Some("https://truyen.moe");

#[path = "../../../../../templates/mihon_bfang/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
