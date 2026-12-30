//! MangaLivreBlog.kt. Public, fully embedded chapter indexes only.
use crate::{SITE, navigation::*, reader::*, shared::*};
inputs!(public, page, menu, parameter, terms, shown);

const OPTIONS: &[Menu] = &[
    Menu {
        id: "rating_min",
        label: "Avaliação Mínima",
        items: &[
            ("Qualquer avaliação", "0"),
            ("1 ou mais", "1"),
            ("2 ou mais", "2"),
            ("3 ou mais", "3"),
            ("4 ou mais", "4"),
            ("5 ou mais", "5"),
            ("6 ou mais", "6"),
            ("7 ou mais", "7"),
            ("8 ou mais", "8"),
            ("9 ou mais", "9"),
            ("10 ou mais", "10"),
        ],
    },
    Menu {
        id: "sort",
        label: "Ordenar por",
        items: &[
            ("Título", "title"),
            ("Data de adição", "date"),
            ("Avaliação", "rating"),
        ],
    },
    Menu {
        id: "order",
        label: "Ordem",
        items: &[("Crescente", "asc"), ("Decrescente", "desc")],
    },
];
pub fn filters() -> Vec<FilterDef> {
    OPTIONS.iter().map(Menu::definition).collect()
}
pub fn validate(path: &str) -> ResultOf<()> {
    if path.len() > 180 || path.ends_with('/') || path.starts_with("manga/page/") {
        return Err(DENIED.into());
    }
    work_path(path, "manga/")
}
pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with("https://") {
        return Ok(one_book(details(local(q)?.trim_end_matches('/'))?));
    }
    let (url, rows, next) = match mode {
        "popular" => (
            format!("{SITE}/manga/page/{n}/?ordem=popular"),
            ".manga-archive-grid article.home-manga-card",
            ".manga-archive-pagination a.next",
        ),
        "latest" => (
            format!("{SITE}/?atualizacoes={n}"),
            ".home-latest-grid article.home-manga-card",
            ".home-latest-pagination span.is-current + a",
        ),
        _ => {
            let mut url = if q.is_empty() {
                format!("{SITE}/pesquisa")
            } else {
                format!("{SITE}/")
            };
            parameter(&mut url, "s", q);
            for option in OPTIONS {
                if !filter_text(f, option.id).is_empty() {
                    parameter(&mut url, option.id, option.selected(f)?);
                }
            }
            if n > 1 {
                parameter(&mut url, "paged", &n.to_string());
            }
            (
                url,
                ".manga-grid.search-results-grid .manga-card",
                "a.next.page-numbers",
            )
        }
    };
    let doc = page(&url)?;
    let mut books = vec![];
    for node in doc.select(rows)? {
        let link = if mode == "search" {
            "a.manga-card-link"
        } else {
            "h3 a"
        };
        let path = local(&attr(&node, link, "href")?.ok_or(BAD)?)?;
        let path = path.trim_end_matches('/');
        validate(path)?;
        let title = if mode == "search" {
            attr(&node, "img", "alt")?.or(field(&node, "h3.manga-card-title")?)
        } else {
            field(&node, link)?
        };
        books.push(book(
            path,
            &title.ok_or(BAD)?,
            attr(&node, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(next)?.is_some(),
    })
}
fn series(path: &str) -> ResultOf<(Node, String)> {
    validate(path)?;
    let doc = page(&format!("{SITE}/{path}/"))?;
    let title = field(&doc, "h1.manga-title")?.ok_or(BAD)?;
    Ok((doc, title))
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title) = series(path)?;
    let mut author = None;
    let mut status = None;
    for row in doc.select(".manga-meta-item")? {
        let value = field(&row, ".meta-value")?;
        match field(&row, ".meta-label")?.as_deref() {
            Some("Autor:") => author = value,
            Some("Status:") => {
                status = match value.as_deref() {
                    Some("Em Lançamento" | "Em Andamento") => Some("Ongoing".into()),
                    Some("Completo") => Some("Completed".into()),
                    Some("Cancelado") => Some("Cancelled".into()),
                    Some("Pausado" | "Hiato") => Some("Hiatus".into()),
                    _ => None,
                }
            }
            _ => {}
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author,
        status,
        description: field(&doc, ".synopsis-content")?,
        genres: terms(&doc, ".manga-tags a")?,
        cover_url: cover(attr(&doc, ".manga-cover img", "src")?.as_deref()),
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
    let block = doc.select_first(".chapters-container")?.ok_or(BAD)?;
    let total = block
        .attr("data-total-chapters")
        .ok_or(UNSUPPORTED)?
        .parse::<usize>()
        .map_err(|_| BAD)?;
    let rows = block.select(".chapters-list .chapter-item")?;
    // Later batches require a different session-bound AJAX operation. Do
    // not treat an incomplete index as the entire saved series.
    if total != rows.len() {
        return Err(UNSUPPORTED.into());
    }
    let mut dates = vec![];
    for row in rows {
        if !shown(&row)? {
            continue;
        }
        let id = chapter_link(path, &attr(&row, ".chapter-link", "href")?.ok_or(BAD)?)?;
        let label = field(&row, ".chapter-number")?.unwrap_or_else(|| "Capítulo".into());
        page.chapters.push(chapter(path, &id, &label, None)?);
        dates.push(field(&row, ".chapter-date")?.unwrap_or_default());
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index {
        page,
        publication: Publication::titled(&title),
    })
}
pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = page(&format!("{SITE}/{id}"))?;
    visible_pages(&doc, id, ".chapter-image-container img")
}
