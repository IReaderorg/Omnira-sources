// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/all/lezhin and lib-multisrc/balcony. See NOTICE.
const SITE: &str = "https://www.lezhinth.com";
const ORIGINS: &[&str] = &["https://www.lezhinth.com"];
const LANGUAGE: &str = "th";
const NAME: &str = "Lezhin";
const ID: &str = "org.omnira.th.lezhin";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Lezhin · th";
const MATURE: bool = true;
const LATEST: bool = true;
const TENANT: &str = "LEZHINTH_COM";
const SORT_LABEL: &str = "เรียงตาม";
const SORTS: [&str; 3] = ["ยอดนิยม", "อัปเดตล่าสุด", "เรื่องใหม่"];

#[path = "../../../../../templates/mihon_balcony/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
