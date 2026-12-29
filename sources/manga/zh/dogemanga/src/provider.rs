use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "m/")
}

fn list(mode: &str, q: &str, n: u32) -> ResultOf<Option<Value>> {
    if mode == "search" {
        let mut url = format!("{SITE}/_search?q={}", encode_query_component(q));
        if n > 1 {
            url.push_str(&format!("&o={}", (n - 1) * 24));
        }
        return xhr_json(&url).map(Some);
    }
    if n > 5 {
        return Err(LIMIT.into());
    }
    let mut url = format!("{SITE}/_search");
    if mode == "latest" {
        url.push_str("?s=1");
    }
    let mut visited = std::collections::BTreeSet::new();
    for page in 1..=n {
        if !visited.insert(url.clone()) {
            return Err(BAD.into());
        }
        let data = xhr_json(&url)?;
        if page == n {
            return Ok(Some(data));
        }
        let Some(next) = data["next"].as_str() else {
            return Ok(None);
        };
        url = image(SITE, next)?;
        if !url.starts_with(&format!("{SITE}/_search?")) {
            return Err(DENIED.into());
        }
    }
    Err(BAD.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/m/")) {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    let Some(data) = list(mode, q, n)? else {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    };
    let mut html = String::new();
    for card in array(&data["manga_cards"])? {
        html.push_str(card.as_str().ok_or(BAD)?);
    }
    let doc = Node::parse(&html)?;
    for card in doc.select(".site-card[data-manga-id]")? {
        let Some(title) = field(&card, ".site-card__manga-title")? else {
            continue;
        };
        let path = format!("m/{}", card.attr("data-manga-id").ok_or(BAD)?);
        validate(&path)?;
        books.push(book(
            &path,
            &title,
            attr(&card, "img.card-img-top", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["next"].is_string(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&format!("{key}?l=en"))?;
    let card = doc
        .select_first(".site-main-content > .site-card")?
        .ok_or(BAD)?;
    let authors: Vec<_> = card.select("h4 a")?.iter().map(Node::text).collect();
    let info = field(&card, "small")?.unwrap_or_default();
    let status = if info.contains("status: Ongoing") {
        Some("Ongoing".into())
    } else if info.contains("status: Finished") {
        Some("Completed".into())
    } else {
        None
    };
    Ok(BookDetails {
        key,
        title: field(&card, ".site-card__manga-title")?.ok_or(BAD)?,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status,
        genres: vec![],
        description: field(&card, ".site-card__brief")?,
        cover_url: cover(attr(&card, "img.site-manga__cover-image", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}?l=en"))?;
        for link in doc.select("#site-manga__tab-pane-all .site-manga-thumbnail__link")? {
            let route = href(&link)?;
            let id = route.rsplit('/').next().ok_or(BAD)?;
            let title = field(&link, "span.text-center")?.ok_or(BAD)?;
            chapters.push(chapter(path, id, &title, None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        &format!("p/{id}"),
        "img.site-reader__image[data-page-image-url]",
        &["data-page-image-url"],
        false,
    )
}
