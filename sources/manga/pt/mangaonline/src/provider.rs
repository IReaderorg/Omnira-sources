//! MangaOnline.kt. One public WordPress site with genre, chapter and series URLs.
use crate::{SITE, navigation::*, reader::*, shared::*};
inputs!(public, page, shown, terms, parameter, select, at);

pub fn filters() -> Vec<FilterDef> {
    vec![]
}
fn route(path: &str, prefix: &str) -> ResultOf<()> {
    if path.trim_end_matches('/').len() <= prefix.len() {
        return Err(DENIED.into());
    }
    work_path(path, prefix)
}
pub fn validate(path: &str) -> ResultOf<()> {
    route(path, "manga/")
}

fn original(url: &str) -> Option<String> {
    let mut art = cover(Some(url))?;
    let (stem, ext) = art.rsplit_once('.')?;
    if let Some((base, size)) = stem.rsplit_once('-')
        && let Some((w, h)) = size.split_once('x')
        && decimal(w).is_ok()
        && decimal(h).is_ok()
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
    {
        art = format!("{base}.{ext}")
    }
    Some(art)
}
fn parent(doc: &Node, url: &str) -> ResultOf<Option<String>> {
    let Some(link) = attr(doc, "a.back-to-manga", "href")? else {
        return Ok(None);
    };
    let path = local(&at(url, &link)?)?;
    validate(&path)?;
    Ok(Some(path))
}
pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let suffix = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let url = if mode == "popular" {
        format!("{SITE}/manga/{suffix}")
    } else if q.contains("://") {
        let path = local(q)?;
        if path.starts_with("genre/") {
            route(&path, "genre/")?;
            format!("{SITE}/{}/{suffix}", path.trim_end_matches('/'))
        } else {
            if n > 1 {
                return Err("source.removed".into());
            }
            let work = if path.starts_with("capitulo/") {
                route(&path, "capitulo/")?;
                parent(&page(q)?, q)?.ok_or(DENIED)?
            } else {
                validate(&path)?;
                format!("{}/", path.trim_end_matches('/'))
            };
            return Ok(one_book(details(&work)?));
        }
    } else {
        let mut url = format!("{SITE}/{suffix}");
        parameter(&mut url, "s", q);
        url
    };
    let doc = page(&url)?;
    let mut books = vec![];
    for node in doc.select(".manga-card-modern, .manga-card")? {
        if !shown(&node)? {
            continue;
        }
        let path = local(&at(&url, &need(&node, "a@href")?)?)?;
        validate(&path)?;
        let art = attr(&node, "img", "src")?
            .and_then(|v| at(&url, &v).ok())
            .and_then(|v| original(&v));
        books.push(book(&path, &need(&node, "h3")?, art.as_deref())?)
    }
    let has_next_page = !books.is_empty() && doc.select_first("a.next.page-numbers")?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    validate(path)?;
    let url = format!("{SITE}/{path}");
    let doc = page(&url)?;
    let mut status = None;
    for row in doc.select(".manga-meta-item")? {
        if field(&row, ".meta-label")?
            .is_some_and(|s| s.trim_end_matches(':').eq_ignore_ascii_case("Status"))
        {
            status = match need(&row, ".meta-value")?.to_lowercase().as_str() {
                "em andamento" => Some("Ongoing".into()),
                "completo" => Some("Completed".into()),
                "hiato" => Some("Hiatus".into()),
                "cancelado" => Some("Cancelled".into()),
                _ => None,
            };
            break;
        }
    }
    let mut genres = terms(&doc, ".manga-tag")?;
    genres.retain(|s| !s.chars().all(|c| c.is_ascii_digit()));
    let cover_url = attr(&doc, "img.manga-cover-image", "src")?
        .and_then(|v| at(&url, &v).ok())
        .and_then(|v| original(&v));
    Ok(BookDetails {
        key: url,
        title: need(&doc, "h1.manga-title")?,
        genres,
        status,
        cover_url,
        author: None,
        description: field(&doc, ".synopsis-content")?,
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let url = format!("{SITE}/{path}");
    let doc = page(&url)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for node in doc.select(".chapters-list li.chapter-item")? {
        if !shown(&node)? {
            continue;
        }
        let href = need(&node, "a.chapter-link@href")?;
        let id = chapter_link(path, &at(&url, chapter_address(&href))?)?;
        route(&id, "capitulo/")?;
        let title = need(&node, ".chapter-number")?;
        chapters.push(chapter(path, &id, &title, None)?);
        dates.push(field(&node, ".chapter-date")?.unwrap_or_default());
    }
    upload_dates(&mut chapters, &dates);
    chapters.reverse();
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    route(id, "capitulo/")?;
    let url = format!("{SITE}/{id}");
    let doc = page(&url)?;
    if parent(&doc, &url)?
        .is_some_and(|other| other.trim_end_matches('/') != path.trim_end_matches('/'))
    {
        return Err(DENIED.into());
    }
    visible_pages(&doc, id, "img.chapter-image")
}
