use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("Any", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        TYPE.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn genre(name: &str) -> ResultOf<String> {
    let doc = document(&format!("{SITE}/tax/genre/"))?;
    for a in doc.select("a[href^='/tax/genre/']")? {
        let path = href(&a)?;
        let slug = path
            .strip_prefix("tax/genre/")
            .ok_or(BAD)?
            .trim_end_matches('/');
        if a.text().eq_ignore_ascii_case(name) || slug == name {
            work_path(slug, "")?;
            return Ok(format!("tax/genre/{slug}/"));
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}/", raw.split(['/', '?']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let tag = filter_text(filters, "genre");
    let kind = TYPE.selected(filters)?.unwrap_or("");
    let route = match mode {
        "popular" => "popular/".into(),
        "latest" => String::new(),
        _ if matches!(q, "." | "..") => return Err(UNSUPPORTED.into()),
        _ if !q.is_empty() => format!("search/{}/", encode(q)),
        _ if !tag.is_empty() => genre(tag)?,
        _ if !kind.is_empty() => format!("type/{kind}/"),
        _ => "comic-list/".into(),
    };
    let doc = document(&format!("{SITE}/{route}?page={}", n * 3))?;
    let mut seen = std::collections::BTreeSet::new();
    let mut books = vec![];
    let end = n as usize * 54;
    for a in doc.select("a.relative.overflow-hidden[href^='/manga/']:has(img.lazyimage)")? {
        let path = href(&a)?;
        validate(&path)?;
        if !seen.insert(path.clone()) || seen.len() <= end - 54 {
            continue;
        }
        let img = a.select_first("img")?.ok_or(BAD)?;
        books.push(book(
            &path,
            &img.attr("alt").ok_or(BAD)?,
            img.attr("data-src").as_deref(),
        )?);
        if seen.len() == end {
            break;
        }
    }
    Ok(BookPage {
        books,
        has_next_page: seen.len() >= end,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    genres.extend(field(&doc, "div.rounded-l-full")?);
    genres.extend(doc.select("a[href^='/tax/genre/']")?.iter().map(Node::text));
    let mut authors = vec![];
    for group in doc.select("div:has(> p)")? {
        let mut after = false;
        for p in group.select(":scope > p")? {
            let value = p.text();
            if after {
                authors.push(value);
            } else if value.contains("Author") {
                after = true;
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.font-kghappy")?.ok_or(BAD)?,
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: field(&doc, "div.rounded-r-full")?,
        cover_url: cover(attr(&doc, "meta[property='og:image']", "content")?.as_deref()),
        description: field(&doc, "div.mt-4.w-full > p")?.map(|s| s.replace("&#x20;", "")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "div.overflow-y-auto > a[href*='/chapter-']", |a| {
        field(a, "p")?.ok_or_else(|| BAD.into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "img.imgku:not(.langsungload)", &["src"], false)
}
