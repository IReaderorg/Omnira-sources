// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/all/lezhin and lib-multisrc/balcony. See NOTICE.
const SITE: &str = "https://www.lezhinde.com";
const ORIGINS: &[&str] = &["https://www.lezhinde.com"];
const LANGUAGE: &str = "de";
const NAME: &str = "Lezhin";
const ID: &str = "org.omnira.de.lezhin";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Lezhin · de";
const MATURE: bool = true;
const LATEST: bool = true;
const TENANT: &str = "LEZHINDE_COM";
const SORT_LABEL: &str = "Sortieren";
const SORTS: [&str; 3] = ["Beliebt", "Neueste", "Neue Serien"];

#[path = "../../../../../templates/mihon_balcony/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
