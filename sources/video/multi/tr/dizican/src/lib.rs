// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizican";
    const KEY: &'static str = "dizican";
    const BASE: &'static str = "https://dizican.cc";
    const NAME: &'static str = "DiziCaN";
    const INFO: &'static str = "Dizi kategorileri ve sezon numaralı bölümler.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("seri/", "series"),
        ("series/", "series"),
        ("bolum/", "series"),
        ("film/", "movie"),
        ("", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");
    const HAS_ALTERNATIVES: bool = true;

    shelves!(
        "gerilim", "Gerilim", "category/gerilim-filmleri-izle/";
        "aksiyon", "Aksiyon", "dizi-kategori/aksiyon-dizileri-izle/";
        "dram", "Dram", "dizi-kategori/dram-dizileri-izle/";
        "komedi", "Komedi", "dizi-kategori/komedi-dizileri-izle/";
        "korku", "Korku", "dizi-kategori/korku-dizileri-izle/";
        "romantik", "Romantik", "dizi-kategori/romantik-dizileri-izle/";
        "bilim-kurgu", "Bilim Kurgu", "dizi-kategori/bilim-kurgu-dizileri-izle/";
        "gizem", "Gizem", "dizi-kategori/gizem-dizileri-izle/";
        "suc", "Suç", "dizi-kategori/suc-dizileri-izle/";
    );

    fn cards(_section: &str) -> &'static str {
        "div.col-lg-8 a[href], div.dz-grid a[href]"
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
