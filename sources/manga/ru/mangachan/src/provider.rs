//! MangaChan.searchMangaUrl and the title anchors of MultiChan result cards.
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
#[path = "../../../../../templates/mihon_multichan/provider.rs"]
mod base;
pub use base::{chapters, details, filters, images, validate};

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(result) = crate::links::linked(q, n, "manga/", false)? {
        return Ok(result);
    }
    if mode != "search" || q.is_empty() {
        return base::catalog(mode, q, n, filters);
    }
    let doc = document(&format!(
        "{SITE}/?do=search&subaction=search&story={}&search_start={n}",
        encode(q)
    ))?;
    let mut books = Vec::new();
    for card in doc.select("div.content_row")? {
        let Some(link) = card.select_first("h2 > a")? else {
            continue;
        };
        let Some(path) = href(&link).ok().filter(|p| validate(p).is_ok()) else {
            continue;
        };
        let title = card
            .attr("title")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| link.text());
        if !title.trim().is_empty() {
            books.push(book(&path, &title, attr(&card, "img", "src")?.as_deref())?);
        }
    }
    let has_next_page = doc.select("a")?.iter().any(|a| {
        let text = a.text();
        text.contains("Вперед") || text.contains("Вперёд") || text.contains("Далее")
    });
    Ok(BookPage {
        books,
        has_next_page,
    })
}
