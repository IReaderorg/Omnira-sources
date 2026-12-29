// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.birasyadizi";
    const KEY: &'static str = "birasyadizi";
    const BASE: &'static str = "https://www.birasyadizi.cx";
    const NAME: &'static str = "BirAsyaDizi";
    const INFO: &'static str = "Türlere göre Asya dizileri ve altyazı seçenekleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("seri/", "series"),
        ("series/", "series"),
        ("bolum/", "series"),
        ("", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");
    const HAS_ALTERNATIVES: bool = true;
    const PAGED_SEARCH: bool = true;

    shelves!(
        "aile", "Aile", "category/aile/";
        "aksiyon", "Aksiyon", "category/aksiyon/";
        "animasyon", "Animasyon", "category/animasyon/";
        "arkadaslik", "Arkadaşlık", "category/arkadaslik/";
        "belgesel", "Belgesel", "category/belgesel/";
        "bilim-kurgu", "Bilim Kurgu", "category/bilim-kurgu/";
        "dram", "Dram", "category/dram/";
        "fantastik", "Fantastik", "category/fantastik/";
        "gizem", "Gizem", "category/gizem/";
        "komedi", "Komedi", "category/komedi/";
        "korku", "Korku", "category/korku/";
        "macera", "Macera", "category/macera/";
        "romantik", "Romantik", "category/romantik/";
    );

    fn cards(_section: &str) -> &'static str {
        "div.sayfa-sol a[href], div.icerik a[href]"
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
