//! Adapted from Keiyoushi's MooToon and Qtoon (Apache-2.0).
//! The public genre forms, interleaving, comic codes and viewer parameters
//! coincide. The item parsers and free-access markers differ by store.
use super::{
    COVER, DOMAIN, GENRE, LIST, SORT, TYPE, VIEW, chapter_index, lookup, metadata, viewer,
};
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![TYPE.definition(), SORT.definition(), GENRE.definition()]
}

pub fn code(value: &str) -> ResultOf<&str> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(value)
}

fn id(path: &str) -> ResultOf<&str> {
    code(path.strip_prefix(LIST).ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    id(path).map(|_| ())
}

fn thumbnail(id: &str) -> String {
    format!("{COVER}/co/{}/{id}/{id}_ve_b.jpg", &id[..1])
}

pub fn card(id: &str, title: &str) -> ResultOf<BookItem> {
    let path = format!("{LIST}{}", code(id)?);
    book(&path, title, Some(&thumbnail(id)))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    let kinds = TYPE.selected(filters)?.unwrap_or("TD");
    if !q.is_empty() {
        if n > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        if let Some((host, route)) = q.strip_prefix("https://").and_then(|s| s.split_once('/'))
            && host
                .strip_prefix("m.")
                .or_else(|| host.strip_prefix("www."))
                .unwrap_or(host)
                == DOMAIN
        {
            let (path, args) = route.split_once('?').ok_or(DENIED)?;
            if Some(path) != LIST.split_once('?').map(|p| p.0) && path != VIEW {
                return Err(DENIED.into());
            }
            let series = args
                .split('&')
                .find_map(|p| p.strip_prefix("tcode="))
                .ok_or(BAD)?;
            return Ok(one_book(details(&format!("{LIST}{}", code(series)?))?));
        }
        return Ok(BookPage {
            books: lookup(q, kinds)?,
            has_next_page: false,
        });
    }
    let sort = match mode {
        "popular" => "C",
        "latest" => "N",
        _ => SORT.selected(filters)?.unwrap_or("C"),
    };
    let genres = GENRE.selected(filters)?.unwrap_or(GENRE.options[0].1);
    let (webtoon, comic) = genres.split_once(':').ok_or(BAD)?;
    let mut rows = vec![];
    let mut has_next_page = false;
    for (kind, genre) in [('T', webtoon), ('D', comic)] {
        if !kinds.contains(kind) || genre == "-" {
            continue;
        }
        let (items, more) = super::list(kind, genre, sort, (n - 1) * 30)?;
        has_next_page |= more;
        for (order, row) in array(&items["title"])?.iter().enumerate() {
            rows.push((
                order,
                card(required(&row["tcode"])?, required(&row["tname"])?)?,
            ));
        }
    }
    rows.sort_by_key(|p| p.0);
    books.extend(rows.into_iter().map(|p| p.1));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn page(path: &str) -> ResultOf<Node> {
    let doc = document(&format!("{SITE}/{path}"))?;
    if doc.select_first(super::TITLE)?.is_none() {
        return Err(DENIED.into());
    }
    Ok(doc)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = page(path)?;
    metadata(&doc, format!("{SITE}/{path}"), Some(thumbnail(id(path)?)))
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = page(path)?;
        chapters = chapter_index(&doc, path, id(path)?)?;
        chapters.reverse();
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, chapter: &str) -> ResultOf<Images> {
    let url = format!(
        "{SITE}/{VIEW}?tcode={}&cuid={}&isview=R",
        id(path)?,
        encode(chapter)
    );
    let urls = viewer(&document(&url)?)?;
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
