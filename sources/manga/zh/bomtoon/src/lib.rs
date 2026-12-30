// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/all/bomtoon and lib-multisrc/balcony. See NOTICE.
const SITE: &str = "https://www.bomtoon.tw";
const ORIGINS: &[&str] = &["https://www.bomtoon.tw"];
const LANGUAGE: &str = "zh";
const NAME: &str = "Bomtoon";
const ID: &str = "org.omnira.zh.bomtoon";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Bomtoon · zh";
const MATURE: bool = true;
const LATEST: bool = true;
const TENANT: &str = "BOMTOON_TW";
const SORT_LABEL: &str = "排序";
const SORTS: [&str; 3] = ["人氣", "最近更新", "新作"];

#[path = "../../../../../templates/mihon_balcony/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
