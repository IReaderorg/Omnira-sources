use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "カテゴリーグループ",
    options: &[
        ("人気", "popularity"),
        ("同人誌", "fanzine"),
        ("商業誌", "magazine"),
        ("急上昇", "trend"),
        ("高評価", "rated"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (category, slug) = path.trim_end_matches('/').split_once('/').ok_or(DENIED)?;
    if category.is_empty() || !category.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(DENIED.into());
    }
    decimal(slug.strip_prefix("mo").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let suffix = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let url = if !q.is_empty() {
        format!("{SITE}/{suffix}?s={}", encode(q))
    } else {
        let group = if mode == "popular" {
            "popularity"
        } else {
            CATEGORY.selected(filters)?.unwrap_or("popularity")
        };
        format!("{SITE}/{group}/{suffix}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for link in doc
        .select_first("div.post-list")?
        .ok_or(BAD)?
        .select(":scope > a")?
    {
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&link, "span")?.ok_or(BAD)?,
            attr(&link, "div.post-list-image > img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("div.wp-pagenavi > a.nextpostslink")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut authors = vec![];
    let mut genres = vec![];
    let mut lines = vec![];
    lines.extend(field(&doc, "#post-number")?);
    for group in doc.select("#post-tag > div.post-tag-table")? {
        let label = field(&group, "div.post-tag-title")?.ok_or(BAD)?;
        let tags: Vec<_> = group
            .select("div.post-tags > a")?
            .iter()
            .map(Node::text)
            .collect();
        match label.as_str() {
            "作者" | "サークル" => authors.extend(tags),
            "内容" => genres = tags,
            _ => lines.push(format!("{label} {}", tags.join(", "))),
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "#post-data > h1")?.ok_or(BAD)?,
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: (!lines.is_empty()).then(|| lines.join("\n")),
        status: Some("Completed".into()),
        cover_url: cover(attr(&doc, "#post-hentai img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::oneshot::chapters(path, n, "単一章")
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    crate::oneshot::gallery(path, "#post-data > h1", "#post-hentai img", "src")
}
