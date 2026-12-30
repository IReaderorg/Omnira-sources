// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/all/bomtoon and lib-multisrc/balcony. See NOTICE.
const SITE: &str = "https://www.bomtoon.com";
const ORIGINS: &[&str] = &["https://www.bomtoon.com"];
const LANGUAGE: &str = "ko";
const NAME: &str = "Bomtoon";
const ID: &str = "org.omnira.ko.bomtoon";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Bomtoon · ko";
const MATURE: bool = true;
const LATEST: bool = true;
const TENANT: &str = "BOMTOON_COM";
const SORT_LABEL: &str = "정렬";
const SORTS: [&str; 3] = ["인기순", "업데이트순", "신작순"];

#[path = "../../../../../templates/mihon_balcony/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
