use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "Thể loại".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.ends_with(".html") {
        return Err(DENIED.into());
    }
    work_path(path, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q.strip_prefix(&format!("{SITE}/")) {
        let raw = local_path(link)?;
        let path = match raw.split_once('/') {
            Some((slug, rest)) if rest.starts_with("chapter-") && rest.ends_with(".html") => {
                format!("{slug}.html")
            }
            _ => raw,
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let genre = filter_text(filters, "genre");
    let suffix = if n > 1 {
        format!("/page/{n}")
    } else {
        String::new()
    };
    let url = match mode {
        "popular" => format!("{SITE}/xem-nhieu-nhat{suffix}"),
        "latest" => format!("{SITE}/moi-cap-nhat{suffix}"),
        _ if q.trim().is_empty() && !genre.is_empty() => {
            work_path(genre, "")?;
            format!("{SITE}/category/{genre}{suffix}")
        }
        _ if q.trim().is_empty() => format!("{SITE}/xem-nhieu-nhat{suffix}"),
        _ => format!("{SITE}/{}?s={}", suffix.trim_start_matches('/'), encode(q)),
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("section.container-box-manga .card.card-manga")? {
        let a = card
            .select_first("div.card-manga-body > a[href]")?
            .ok_or(BAD)?;
        let path = href(&a)?;
        validate(&path)?;
        let src = attr(&card, "img.card-img-top", "src")?.or(attr(
            &card,
            "img.card-img-top",
            "data-src",
        )?);
        books.push(book(
            &path,
            &field(&a, "h2.card-manga-title")?.ok_or(BAD)?,
            src.as_deref(),
        )?);
    }
    let has_next_page = doc
        .select_first(&format!(".pagination a.page-link[data-page='{}']", n + 1))?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut status = None;
    for span in doc.select(".card.mb-3 .manga-info span")? {
        if span.text().contains("Status:") {
            status = field(&span, "strong")?;
        }
    }
    let src = attr(
        &doc,
        ".card.mb-3 img.single-thumbnail, .card.mb-3 img",
        "src",
    )?
    .or(attr(
        &doc,
        ".card.mb-3 img.single-thumbnail, .card.mb-3 img",
        "data-src",
    )?);
    Ok(BookDetails {
        key,
        title: field(&doc, ".card.mb-3 h3.card-title, .pagetitle h1")?.ok_or(BAD)?,
        status,
        author: None,
        genres: doc
            .select(".card.mb-3 .manga-info .categories a")?
            .iter()
            .map(|a| a.text())
            .collect(),
        description: field(&doc, ".card.mb-3 p.desc")?,
        cover_url: cover(src.as_deref()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut links = vec![];
    for card in doc.select("div.card")? {
        if field(&card, "h2.card-title")?.is_some_and(|s| s.contains("Chapters")) {
            links.extend(card.select("li.list-group-item a[href]")?);
        }
    }
    if links.is_empty() {
        links = doc.select("li.list-group-item a[href*='/chapter-']")?;
    }
    let mut chapters = vec![];
    for link in links {
        let name = field(&link, "span.fw-bold")?.unwrap_or_else(|| link.text());
        chapters.push(chapter(path, &href(&link)?, &name, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut pages = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for selector in [
        "#chapter-content img[src], #chapter-content img[data-src]",
        "#chapter-content img, .chapter-content img",
    ] {
        for img in doc.select(selector)? {
            let Some(src) = img
                .attr("src")
                .filter(|v| !v.is_empty())
                .or_else(|| img.attr("data-src"))
            else {
                continue;
            };
            if src.starts_with("data:")
                || src
                    .split('?')
                    .next()
                    .is_some_and(|v| v.ends_with("/bn.png"))
            {
                continue;
            }
            let url = image(SITE, &src)?;
            if seen.insert(url.clone()) {
                pages.push(url);
            }
        }
        if !pages.is_empty() {
            break;
        }
    }
    Ok(Images::Direct(pages))
}
