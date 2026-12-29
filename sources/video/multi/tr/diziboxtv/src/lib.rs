// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.diziboxtv";
    const KEY: &'static str = "diziboxtv";
    const BASE: &'static str = "https://diziboxtv.com";
    const NAME: &'static str = "DiziBoxTv";
    const INFO: &'static str = "Açıkça listelenmiş filmler, sezonlar ve bölümler.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("film/", "movie"),
    ];
    const SEARCH: (&'static str, &'static str) = ("ara", "q");
    const EPISODE_QUERY: bool = true;

    shelves!(
        "series", "Diziler", "diziler";
        "films", "Filmler", "filmler";
        "dram", "Dram", "?kategori=Dram";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
