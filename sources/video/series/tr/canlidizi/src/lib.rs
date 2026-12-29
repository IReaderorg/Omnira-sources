// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.canlidizi";
    const KEY: &'static str = "canlidizi";
    const BASE: &'static str = "https://canlidizi.sbs";
    const NAME: &'static str = "CanliDizi";
    const INFO: &'static str = "Dizileri türlere göre bul ve bölümün sunucularını seç.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("ara", "q");

    shelves!(
        "aile", "Aile", "tur/aile";
        "aksiyon-macera", "Aksiyon & Macera", "tur/aksiyon-macera";
        "animasyon", "Animasyon", "tur/animasyon";
        "belgesel", "Belgesel", "tur/belgesel";
        "bilim-kurgu-fantastik", "Bilim Kurgu & Fantastik", "tur/bilim-kurgu-fantastik";
        "cocuklar", "Çocuklar", "tur/cocuklar";
        "dram", "Dram", "tur/dram";
        "gizem", "Gizem", "tur/gizem";
        "komedi", "Komedi", "tur/komedi";
        "reality", "Reality", "tur/reality";
        "savas-politika", "Savaş & Politika", "tur/savas-politika";
        "suc", "Suç", "tur/suc";
        "talk", "Talk Show", "tur/talk";
        "western", "Western", "tur/western";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
