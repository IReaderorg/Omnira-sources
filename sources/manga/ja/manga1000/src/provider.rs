use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("All", ""),
        ("Action", "6"),
        ("Adult", "7"),
        ("Adventure", "8"),
        ("Ecchi", "11"),
        ("Fantasy", "12"),
        ("Harem", "14"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition()]
}

fn lazy(row: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(attr(row, selector, "data-src")?.or(attr(row, selector, "src")?))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut url = format!("{SITE}/");
    if !q.is_empty() {
        url.push_str("search");
        if n > 1 {
            url.push_str(&format!("/page/{n}"));
        }
        url.push_str(&format!("?query={}", encode(q)));
    } else {
        if mode == "search"
            && let Some(id) = CATEGORY.selected(filters)?.filter(|s| !s.is_empty())
        {
            url.push_str(&format!("category/{id}/"));
        }
        if n > 1 {
            url.push_str(&format!("page/{n}/"));
        }
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("article.post.manga")? {
        let Some(link) = card.select_first(".entry-title a")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link.text();
        let thumbnail = lazy(&card, ".featured-thumb img")?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc.select_first("nav.pagination a.next")?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let title = field(&doc, "h1.entry-title")?.ok_or(BAD)?;
    let mut author = None;
    let mut lines = vec![];
    let mut genres = vec![];
    for p in doc.select(".entry-content > p")? {
        let text = p.text();
        if let Some((_, name)) = text.split_once("Author:") {
            author = Some(name.trim().into());
        } else if text.contains("Category:") {
            genres.extend(p.select("a")?.iter().map(Node::text));
        } else {
            lines.push(text);
        }
    }
    Ok(BookDetails {
        key,
        author,
        status: None,
        genres,
        title: title.split(" - ").next().ok_or(BAD)?.into(),
        description: (!lines.is_empty()).then(|| lines.join("\n")),
        cover_url: cover(lazy(&doc, ".entry-content img")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, ".chaplist table tbody tr td a", |a| {
        let name = a.text();
        Ok(if name.is_empty() {
            "Chapter".into()
        } else {
            name
        })
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select(".entry-content img")? {
        let src = img
            .attr("data-src")
            .filter(|s| !s.is_empty())
            .or_else(|| img.attr("src"));
        if let Some(value) = src.filter(|s| !s.is_empty() && !s.contains("lazy.png")) {
            urls.push(image(SITE, &value)?);
        }
    }
    Ok(Images::Direct(urls))
}
