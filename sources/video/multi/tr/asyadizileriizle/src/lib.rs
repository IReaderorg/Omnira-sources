// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.asyadizileriizle";
    const KEY: &'static str = "asyadizileriizle";
    const BASE: &'static str = "https://asyadizileriizle.com";
    const NAME: &'static str = "Asyadizileriizle";
    const INFO: &'static str = "Dizi arşivi ve son bölümler. Oynatıcılar ayrı seçim gerektirir.";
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
        "archive", "Dizi Arşivi", "dizi-arsivi/";
        "latest", "Son Bölümler", "";
    );

    fn cards(_section: &str) -> &'static str {
        match _section {
            "archive" => "div.series-box a[href], div.movie-box a[href]",
            "latest" => "div.episode-box a[href]",
            _ => "div.col-lg-8 a[href], div.movie-box a[href], div.episode-box a[href]",
        }
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
