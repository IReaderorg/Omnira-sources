// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
struct Registration;
fn grid(url: &str) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let mut items = web::catalog::<Channel<Registration>>(&html, "article.card", &[
        ("a[href*='/dizi/']", "href"), ("h3", ""), ("img", "data-src"),
        ("img", "alt"), ("img", "src"),
    ], false)?;
    items.books.retain(|item| bigbull_public::api::name(&item.title).is_some());
    Ok(items)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizilab";
    const KEY: &'static str = "dizilab";
    const BASE: &'static str = "https://dizilab.cc";
    const NAME: &'static str = "Dizilab";
    const INFO: &'static str = "Kore, Çin, Japonya ve Tayland dizilerinin herkese açık bölüm seçenekleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "series", "Diziler", "diziler";
        "kore", "Kore", "tur/kore/";
        "cin", "Çin", "tur/cin/";
        "japonya", "Japonya", "tur/japonya/";
        "tayland", "Tayland", "tur/tayland/";
        "aksiyon", "Aksiyon", "tur/aksiyon/";
        "fantastik", "Fantastik", "tur/fantastik/";
        "romantik", "Romantik", "tur/romantik/";
        "komedi", "Komedi", "tur/komedi/";
        "gerilim", "Gerilim", "tur/gerilim/";
    );

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n != 1 { return Ok(web::empty()); }
        let index = Self::LISTS.iter().position(|v| v.0 == section).ok_or(Failure::Unsupported)?;
        grid(&format!("{}/{}", Self::BASE, Self::PATHS[index]))
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if n != 1 { return Ok(web::empty()); }
        grid(&web::query(&format!("{}/", Self::BASE), "s", term)?)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
