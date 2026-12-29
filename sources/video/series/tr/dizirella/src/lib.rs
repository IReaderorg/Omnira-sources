// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizirella";
    const KEY: &'static str = "dizirella";
    const BASE: &'static str = "https://dizirella.one";
    const NAME: &'static str = "Dizirella";
    const INFO: &'static str = "Kategorilere göre diziler ve ayrı oynatıcı seçenekleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("seri/", "series"),
        ("series/", "series"),
        ("bolum/", "series"),
        ("", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "aile", "Aile", "tur/aile/";
        "aksiyon", "Aksiyon", "tur/aksiyon/";
        "animasyon", "Animasyon", "tur/animasyon/";
        "belgesel", "Belgesel", "tur/belgesel/";
        "dram", "Dram", "tur/dram/";
        "fantastik", "Fantastik", "tur/fantastik/";
        "gerilim", "Gerilim", "tur/gerilim/";
        "gizem", "Gizem", "tur/gizem/";
        "komedi", "Komedi", "tur/komedi/";
        "korku", "Korku", "tur/korku/";
        "romantik", "Romantik", "tur/romantik/";
        "suc", "Suç", "tur/suc/";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
