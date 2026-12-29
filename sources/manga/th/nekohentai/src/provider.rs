use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![
        FilterDef::Text {
            id: "category".into(),
            label: "หมวดหมู่".into(),
        },
        FilterDef::Text {
            id: "genres".into(),
            label: "ประเภท".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")?;
    if matches!(
        path.trim_end_matches('/'),
        "artist"
            | "category"
            | "genre"
            | "year"
            | "controller"
            | "filter"
            | "register"
            | "search"
            | "uploads"
    ) {
        return Err(DENIED.into());
    }
    Ok(())
}

fn grid(doc: &Node, top: bool, paging: bool) -> ResultOf<BookPage> {
    let mut books = vec![];
    let selector = if top {
        ".bg-top div.col-sm-12"
    } else {
        "div.item-grid"
    };
    for card in doc.select(selector)? {
        let a = card
            .select_first(if top { ".sr-title-sm a" } else { "a" })?
            .ok_or(BAD)?;
        let path = format!("{}/", href(&a)?.split('/').next().ok_or(BAD)?);
        validate(&path)?;
        let title = if top {
            a.text()
        } else {
            field(&a, "h2")?.ok_or(BAD)?
        };
        let style = attr(
            &card,
            if top { ".img-top-image" } else { ".poster" },
            "style",
        )?;
        let src = style.as_deref().and_then(|s| {
            s.split_once("url(")?
                .1
                .split_once(')')
                .map(|v| v.0.trim_matches(['\'', '"']))
        });
        books.push(book(&path, &title, src)?);
    }
    Ok(BookPage {
        books,
        has_next_page: paging
            && doc
                .select_first("select.form-control option[selected] + option")?
                .is_some(),
    })
}

fn listing(route: &str, n: u32) -> ResultOf<BookPage> {
    grid(&document(&format!("{SITE}/{route}?page={n}"))?, false, true)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "popular" {
        return grid(&document(&format!("{SITE}/"))?, true, false);
    }
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let route = raw.split('?').next().ok_or(DENIED)?.trim_end_matches('/');
        let (slug, tag) = route.split_once('/').unwrap_or((route, ""));
        if matches!(slug, "genre" | "artist" | "category" | "year") {
            work_path(&tag.replace('+', "%20"), "")?;
            return listing(&format!("{slug}/{tag}/"), n);
        }
        let path = format!("{slug}/");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if !q.is_empty() {
        let doc = form_document(
            &format!("{SITE}/controller/search.php"),
            &format!("keysearch={}", encode(q)),
        )?;
        return grid(&doc, false, false);
    }
    let category = filter_text(filters, "category");
    let genres = filter_text(filters, "genres");
    if category.is_empty() && genres.is_empty() {
        return listing("", n);
    }
    let doc = document(&format!("{SITE}/"))?;
    let (kind, name) = if genres.is_empty() {
        if !doc
            .select("a.nav-link[href*='/category/']")?
            .iter()
            .any(|a| a.text() == category)
        {
            return Err(UNSUPPORTED.into());
        }
        ("category", category)
    } else {
        let available = doc.select("#tags label.item")?;
        let mut args = vec![];
        for name in genres.split(',').map(str::trim) {
            let label = available
                .iter()
                .find(|el| el.text() == name)
                .ok_or(UNSUPPORTED)?;
            let id = attr(label, "input", "value")?.ok_or(BAD)?;
            args.push(format!("filter%5B%5D={}", encode(&id)));
        }
        if args.len() > 1 {
            return grid(
                &form_document(&format!("{SITE}/filter/"), &args.join("&"))?,
                false,
                false,
            );
        }
        ("genre", genres)
    };
    if matches!(name, "." | "..") || name.contains(['/', '\\']) {
        return Err(DENIED.into());
    }
    listing(&format!("{kind}/{}/", encode(name).replace("%20", "+")), n)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    let mut authors = vec![];
    for row in doc.select("div.col-md-9 > div.row.mt-3")? {
        let label = field(&row, ".col-2")?;
        for a in row.select(".col-9 a")? {
            let text = a.text();
            match label.as_deref() {
                Some("ศิลปิน") if !matches!(text.as_str(), "Unknown" | "Unknows") => {
                    authors.push(text)
                }
                Some("หมวดหมู่" | "ประเภท") if !genres.contains(&text) => {
                    genres.push(text)
                }
                _ => {}
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        description: None,
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: doc
            .select_first("#manga-content")?
            .map(|_| "Completed".into()),
        cover_url: cover(attr(&doc, "img.img-thumbnail", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    if doc.select_first("#manga-content")?.is_some() {
        let name = field(&doc, "div.heading:has(i.fa-star) h2")?.ok_or(BAD)?;
        return Ok(ChapterPage {
            chapters: vec![chapter(path, path, &name, None)?],
            has_next_page: false,
        });
    }
    crate::index::reversed(
        path,
        n,
        &doc,
        "select.form-control option",
        "value",
        |path, doc| {
            let mut chapters = vec![];
            for row in doc.select("div.ep-row")? {
                let link = row.select_first("a")?.ok_or(BAD)?;
                let id = format!("{}/", href(&link)?.trim_end_matches('/'));
                chapters.push(chapter(path, &id, &link.text(), None)?);
            }
            Ok(chapters)
        },
    )
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "#manga-content img", &["data-src", "src"], false)
}
