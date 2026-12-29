// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.weboo";
    const KEY: &'static str = "weboo";
    const BASE: &'static str = "https://weboo.com.tr";
    const NAME: &'static str = "Weboo";
    const INFO: &'static str = "Dublajlı, altyazılı ve İngilizce dizilerde açık bölüm bağlantıları.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "q");

    shelves!(
        "dub", "Dublajlı Diziler", "dublajli-diziler.php";
        "sub", "Altyazılı Diziler", "altyazili-diziler.php";
        "english", "İngilizce Diziler", "ingilizce-diziler.php";
    );
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
