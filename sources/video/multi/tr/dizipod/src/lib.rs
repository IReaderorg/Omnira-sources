// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, Public, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
struct Registration;

fn grid(url: &str, page: u32, _searching: bool) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let mut items = web::catalog::<Channel<Registration>>(&html, "ul.list > li", &[
        ("a", "href"),
        ("div.title", ""),
        ("img", "data-src"),
        ("a", "title"),
        ("img", "src"),
    ], false)?;
    items.books.retain(|book| {
        !film_controls::coordinate::excluded(&book.title)
    });
    if !items.books.is_empty() {
        let next = format!("a[href*='/page/{}/'], a[href$='pg={}']", page.saturating_add(1), page.saturating_add(1));
        items.has_next_page = !rows(&html, &next, &[("", "href")], 12)?.is_empty();
    }
    Ok(items)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizipod";
    const KEY: &'static str = "dizipod";
    const BASE: &'static str = "https://dizipod.com";
    const NAME: &'static str = "DiziPod";
    const INFO: &'static str = "Dizi ve film arşivi, bölüm seçimi ve herkese açık sunucular.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("diziler/", "series"),
        ("film/", "movie"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "series", "Son Eklenen Diziler", "diziler/page/{page}/";
        "movies", "Son Eklenen Filmler", "filmler/page/{page}/";
        "aksiyon", "Aksiyon", "tur/aksiyon/?pg={page}";
        "dram", "Dram", "tur/dram/?pg={page}";
        "komedi", "Komedi", "tur/komedi/?pg={page}";
        "gerilim", "Gerilim", "tur/gerilim/?pg={page}";
        "korku", "Korku", "tur/korku/?pg={page}";
        "bilim-kurgu", "Bilim Kurgu", "tur/bilim-kurgu/?pg={page}";
        "fantastik", "Fantastik", "tur/fantastik/?pg={page}";
        "animasyon", "Animasyon", "tur/animasyon/?pg={page}";
        "macera", "Macera", "tur/macera/?pg={page}";
        "romantik", "Romantik", "tur/romantik/?pg={page}";
        "belgesel", "Belgesel", "tur/belgesel/?pg={page}";
        "anime", "Anime", "tur/anime/?pg={page}";
    );

    fn list(key: &str, page: u32) -> Result<BookPage> {
        let n = Self::LISTS.iter().position(|v| v.0 == key).ok_or(Failure::Unsupported)?;
        let path = Self::PATHS[n];
        if page > 1 && !path.contains("{page}") { return Ok(web::empty()); }
        let path = path.replace("{page}", &page.to_string());
        grid(&format!("{}/{path}", Self::BASE), page, false)
    }

    fn search(term: &str, page: u32) -> Result<BookPage> {
        let root = if page == 1 { format!("{}/", Self::BASE) }
            else { format!("{}/page/{page}/", Self::BASE) };
        grid(&web::query(&root, "s", term)?, page, true)
    }

    fn controls(html: &str, edition: omnira_source_sdk::templates::media::Edition<'_>,
        options: &mut bigbull_public::Players) -> Result<()>
    {
        use bigbull_public::api;
        let selector = format!("#episode-player-container[data-post-id]{}", film_controls::PASSIVE);
        let slots = rows(html, &selector, &[("", "data-post-id")], 8)?;
        if slots.is_empty() { return Ok(()); }
        let [slot] = slots.as_slice() else { return Err(Failure::Stale) };
        let id = web::field(slot, 0).filter(|v| v.len() <= 12 && !v.starts_with('0')
            && v.bytes().all(|b| b.is_ascii_digit())).ok_or(Failure::InvalidResponse)?;
        let url = format!("{}/wp/wp-admin/admin-ajax.php?action=get_episode_player&post_id={id}", Self::BASE);
        let payload = api::parse(&web::fetch::<Channel<Self>>(&url)?)?;
        if payload["success"] != true || !api::public(&payload) { return Err(Failure::Unavailable); }
        let data = payload["data"].as_str().filter(|s| s.len() <= 64 * 1024).ok_or(Failure::InvalidResponse)?;
        let expiry = api::expiry(&payload).ok_or(Failure::InvalidResponse)?;
        let selector = format!("iframe[src]:not(.ad):not([srcdoc]):not(.trailer){}", film_controls::PASSIVE);
        for row in rows(data, &selector, &[("", "src"), ("", "title")], 16)? {
            let Some(value) = web::field(&row, 0) else { continue };
            let src = if value.starts_with("//") { format!("https:{value}") } else { value.to_owned() };
            options.push(&src, web::field(&row, 1).unwrap_or_default(), edition, expiry);
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Public<Registration>);
