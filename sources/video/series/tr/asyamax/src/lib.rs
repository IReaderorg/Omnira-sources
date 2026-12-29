// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
struct Registration;

fn grid(url: &str, page: u32, _searching: bool) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let mut items = web::catalog::<Channel<Registration>>(&html, ".post-container", &[
        (".detail .title a", "href"),
        (".detail .title a", ""),
        ("img", "data-src"),
        ("img", "alt"),
        ("img", "src"),
    ], false)?;
    items.books.retain(|book| {
        !film_controls::coordinate::excluded(&book.title)
    });
    if !items.books.is_empty() {
        let next = format!("a[href*='/page/{}/']", page.saturating_add(1));
        items.has_next_page = !rows(&html, &next, &[("", "href")], 12)?.is_empty();
    }
    Ok(items)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.asyamax";
    const KEY: &'static str = "asyamax";
    const BASE: &'static str = "https://asyamax.com";
    const NAME: &'static str = "AsyaMax";
    const INFO: &'static str = "Asya dizileri ve bölüm sayfaları için açık video kaynakları.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "new", "Son Eklenen Bölümler", "category/yeni-eklenen-bolumler/";
        "korea", "Kore Dizileri", "category/kore-dizileri-2/";
        "china", "Çin Dizileri", "category/cin-dizileri-3/";
        "japan", "Japon Dizileri", "category/japon-dizileri-2/";
        "thailand", "Tayland Dizileri", "category/tayland-dizileri-2/";
        "taiwan", "Tayvan Dizileri", "category/tayvan-dizileri-2/";
    );

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let i = Self::LISTS.iter().position(|v| v.0 == section).ok_or(Failure::Unsupported)?;
        let base = format!("{}/{}", Self::BASE, Self::PATHS[i]);
        let url = if n == 1 { base } else { format!("{base}page/{n}/") };
        grid(&url, n, false)
    }

    fn search(term: &str, page: u32) -> Result<BookPage> {
        let root = if page == 1 { format!("{}/", Self::BASE) }
            else { format!("{}/page/{page}/", Self::BASE) };
        grid(&web::query(&root, "s", term)?, page, true)
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
