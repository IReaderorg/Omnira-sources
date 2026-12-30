// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/all/lezhin and lib-multisrc/balcony. See NOTICE.
const SITE: &str = "https://www.lezhin.es";
const ORIGINS: &[&str] = &["https://www.lezhin.es"];
const LANGUAGE: &str = "es";
const NAME: &str = "Lezhin";
const ID: &str = "org.omnira.es.lezhin";
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Lezhin · es";
const MATURE: bool = true;
const LATEST: bool = true;
const TENANT: &str = "LEZHIN_ES";
const SORT_LABEL: &str = "Ordenar";
const SORTS: [&str; 3] = ["Populares", "Recientes", "Nuevas series"];

#[path = "../../../../../templates/mihon_balcony/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
