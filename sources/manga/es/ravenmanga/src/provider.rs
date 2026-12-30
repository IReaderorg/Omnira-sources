//! RavenManga.kt public lists and direct HTML reader.
use crate::{SITE, navigation::*, reader::*, shared::*};
use std::collections::BTreeSet;
inputs!(public, page, terms, shown, clean);

pub fn filters() -> Vec<FilterDef> {
    vec![]
}
pub fn validate(path: &str) -> ResultOf<()> {
    if path.len() > 180 {
        return Err(LIMIT.into());
    }
    clean(path.strip_prefix("sr2/").ok_or(DENIED)?)?;
    Ok(())
}
fn search(doc: &Node, q: &str) -> ResultOf<BookPage> {
    if q.chars().count() < 2 {
        return Err(UNSUPPORTED.into());
    }
    let needle = q.to_lowercase();
    for script in doc.select("script")? {
        let markup = script.outer_html();
        let Some((_, rest)) = markup.split_once("proyectos") else {
            continue;
        };
        let Some(text) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let mut stream = serde_json::Deserializer::from_str(text).into_iter::<Value>();
        let rows = stream.next().ok_or(BAD)?.map_err(|_| BAD)?;
        if !text[stream.byte_offset()..].trim_start().starts_with(';') {
            return Err(BAD.into());
        }
        let mut books = vec![];
        for row in array(&rows)? {
            let title = required(&row["nombre"])?;
            if title.to_lowercase().contains(&needle) {
                let path = format!("sr2/{}", required(&row["slug"])?);
                validate(&path)?;
                books.push(book(&path, title, row["portada"].as_str())?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    Err(BAD.into())
}
pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    // Only the unfiltered comics archive supports subsequent pages.
    if n > 1 && (mode != "search" || !q.is_empty()) {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    if q.starts_with("https://") {
        return Ok(one_book(details(local(q)?.trim_end_matches('/'))?));
    }
    if !q.is_empty() {
        return search(&page(&format!("{SITE}/comics"))?, q);
    }
    let archive = mode == "search";
    let url = if archive {
        format!("{SITE}/comics?page={n}")
    } else {
        format!("{SITE}/")
    };
    let doc = page(&url)?;
    let selector = if mode == "popular" {
        "div#div-diario figure, div#div-semanal figure, div#div-mensual figure"
    } else {
        "section.flex > div.grid > figure"
    };
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for row in doc.select(selector)? {
        let path = local(&attr(&row, "a", "href")?.ok_or(BAD)?)?;
        let path = path.trim_end_matches('/');
        validate(path)?;
        if seen.insert(path.to_owned()) {
            books.push(book(
                path,
                &field(&row, "figcaption")?.ok_or(BAD)?,
                attr(&row, "img", "src")?.as_deref(),
            )?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: archive
            && doc
                .select_first("nav > ul.pagination > li > a[rel=next]")?
                .is_some(),
    })
}

fn series(path: &str) -> ResultOf<(Node, String)> {
    validate(path)?;
    let doc = page(&format!("{SITE}/{path}"))?;
    let title = attr(&doc, "main.wrap-project", "data-project")?.ok_or(BAD)?;
    Ok((doc, title))
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title) = series(path)?;
    let mut genres = vec![];
    for row in doc.select("section#section-sinopsis div.flex")? {
        if row.text().contains("Géneros") {
            genres = terms(&row, "div > a > span")?;
            break;
        }
    }
    let synopsis = terms(&doc, "section#section-sinopsis p")?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: None,
        status: None,
        genres,
        description: (!synopsis.is_empty()).then(|| synopsis.join("\n\n")),
        cover_url: cover(attr(&doc, "#coverProject", "src")?.as_deref()),
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let (doc, title) = series(path)?;
    let mut dates = vec![];
    for row in doc.select("section#section-list-cap div.grid > a")? {
        if !shown(&row)? {
            continue;
        }
        let id = chapter_link(path, &row.attr("href").ok_or(BAD)?)?;
        page.chapters.push(chapter(
            path,
            &id,
            &field(&row, "div#name")?.ok_or(BAD)?,
            None,
        )?);
        dates.push(
            attr(&row, "time", "datetime")?
                .or(field(&row, "time")?)
                .unwrap_or_default(),
        );
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index {
        page,
        publication: Publication::titled(&title),
    })
}
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = page(&format!("{SITE}/{id}"))?;
    visible_pages(&doc, id, "main.contenedor-imagen > section img, main > img")
}
