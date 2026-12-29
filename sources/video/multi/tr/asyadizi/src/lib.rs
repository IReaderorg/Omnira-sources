// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.asyadizi";
    const KEY: &'static str = "asyadizi";
    const BASE: &'static str = "https://asyadizi.com";
    const NAME: &'static str = "AsyaDizi";
    const INFO: &'static str = "Asya dizileri, film ve anime sayfaları ile bölüm sunucuları.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("seri/", "series"),
        ("series/", "series"),
        ("anime/", "series"),
        ("bolum/", "series"),
        ("film/", "movie"),
        ("", "movie"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");
    const HAS_ALTERNATIVES: bool = true;

    shelves!(
        "latest", "Son Eklenenler", "";
        "korea", "Kore Dizileri", "kore-dizileri-izle/";
        "china", "Çin Dizileri", "cin-dizisi-izle/";
        "thailand", "Tayland Dizileri", "tayland-dizileri-izle/";
        "bl", "BL Dizileri", "bl-dizileri-izle/";
        "japan", "Japon Dizileri", "japon-dizileri-izle/";
        "india", "Hint Dizileri", "hint-dizileri-izle/";
        "anime", "Anime", "anime-izle/";
        "movies", "Filmler", "filmler-arsivi/";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
