// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizifon";
    const KEY: &'static str = "dizifon";
    const BASE: &'static str = "https://www.dizifon.cc";
    const NAME: &'static str = "Dizifon";
    const INFO: &'static str = "Asya dizileri ve anime dizininde ülke ve türe göre keşif.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "shows", "Diziler", "tum-diziler/";
        "dram", "Dram", "diziler/dram/";
        "fantastik", "Fantastik", "diziler/fantastik/";
        "genclik", "Gençlik", "diziler/genclik/";
        "komedi", "Komedi", "diziler/komedi/";
        "okul", "Okul", "diziler/okul/";
        "romantik", "Romantik", "diziler/romantik/";
        "tarihi", "Tarihi", "diziler/tarihi/";
        "yasam", "Yaşam", "diziler/yasam/";
        "anime", "Anime", "diziler/anime/";
        "cin-dizileri", "Çin Dizileri", "diziler/cin-dizileri/";
        "japon-dizileri", "Japon Dizileri", "diziler/japon-dizileri/";
        "kore-dizileri", "Kore Dizileri", "diziler/kore-dizileri/";
        "tayland-dizileri", "Tayland Dizileri", "diziler/tayland-dizileri/";
        "aksiyon", "Aksiyon", "diziler/aksiyon/";
        "arkadaslik", "Arkadaşlık", "diziler/arkadaslik/";
        "dogaustu", "Doğaüstü", "diziler/dogaustu/";
        "gerilim", "Gerilim", "diziler/gerilim/";
        "gizem", "Gizem", "diziler/gizem/";
        "hukuk", "Hukuk", "diziler/hukuk/";
        "is", "İş", "diziler/is/";
        "korku", "Korku", "diziler/korku/";
        "medikal", "Medikal", "diziler/medikal/";
        "muzik", "Müzik", "diziler/muzik/";
        "spor", "Spor", "diziler/spor/";
        "suc", "Suç", "diziler/suc/";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
