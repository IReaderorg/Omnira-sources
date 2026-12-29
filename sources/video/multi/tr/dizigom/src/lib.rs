// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizigom";
    const KEY: &'static str = "dizigom";
    const BASE: &'static str = "https://www.dizigom.news";
    const NAME: &'static str = "Dizigom";
    const INFO: &'static str = "Türlerine göre filmler, diziler ve bölüm listeleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("film/", "movie"),
        ("diziler/", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("ara", "q");

    shelves!(
        "aile", "Aile", "tur/aile";
        "aksiyon", "Aksiyon", "tur/aksiyon";
        "animasyon", "Animasyon", "tur/animasyon";
        "belgesel", "Belgesel", "tur/belgesel";
        "bilim-kurgu", "Bilim Kurgu", "tur/bilim-kurgu";
        "dram", "Dram", "tur/dram";
        "fantastik", "Fantastik", "tur/fantastik";
        "gerilim", "Gerilim", "tur/gerilim";
        "gizem", "Gizem", "tur/gizem";
        "komedi", "Komedi", "tur/komedi";
        "korku", "Korku", "tur/korku";
        "romantik", "Romantik", "tur/romantik";
        "suc", "Suç", "tur/suc";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
