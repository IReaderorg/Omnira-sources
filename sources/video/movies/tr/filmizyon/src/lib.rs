// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.filmizyon";
    const KEY: &'static str = "filmizyon";
    const BASE: &'static str = "https://www.filmizyon.net";
    const NAME: &'static str = "Filmizyon";
    const INFO: &'static str = "Film türleri, arama ve izinli oynatıcı seçenekleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("film/", "movie"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "belgesel", "Belgesel", "tur/belgesel-izle/";
        "bilim-kurgu", "Bilim Kurgu", "tur/bilim-kurgu-filmleri-izle/";
        "dram", "Dram", "tur/dram-filmleri-izle/";
        "fantastik", "Fantastik", "tur/fantastik-filmler-izle/";
        "gerilim", "Gerilim", "tur/gerilim-filmleri-izle/";
        "gizem", "Gizem", "tur/gizem-filmleri-izle/";
        "komedi", "Komedi", "tur/komedi-filmleri-izle/";
        "korku", "Korku", "tur/korku-filmleri-izle/";
        "macera", "Macera", "tur/macera-filmleri-izle/";
        "romantik", "Romantik", "tur/romantik-filmler-izle/";
        "suc", "Suç", "tur/suc-filmleri-izle/";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
