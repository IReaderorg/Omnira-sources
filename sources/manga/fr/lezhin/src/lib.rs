// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/all/lezhin and lib-multisrc/balcony. See NOTICE.
const SITE: &str = "https://www.lezhinfr.com";
const ORIGINS: &[&str] = &["https://www.lezhinfr.com"];
const LANGUAGE: &str = "fr";
const NAME: &str = "Lezhin";
const ID: &str = "org.omnira.fr.lezhin";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Lezhin · fr";
const MATURE: bool = true;
const LATEST: bool = true;
const TENANT: &str = "LEZHINFR_COM";
const SORT_LABEL: &str = "Trier";
const SORTS: [&str; 3] = ["Populaires", "Récents", "Nouvelles séries"];

#[path = "../../../../../templates/mihon_balcony/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
