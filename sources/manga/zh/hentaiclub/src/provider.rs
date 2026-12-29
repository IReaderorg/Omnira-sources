use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "分类",
    options: &[("全部", ""), ("R-15", "r15"), ("R-18", "r18")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "tag".into(),
            label: "标签 (输入标签名)".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.starts_with("r18/") && !path.starts_with("r15/") {
        return Err(DENIED.into());
    }
    work_path(path, &path[..4])
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let tag = filter_text(filters, "tag");
    let sort = SORT.selected(filters)?.unwrap_or("");
    let suffix = if n > 1 {
        format!("{n}/")
    } else {
        String::new()
    };
    let url = if !q.is_empty() || !tag.is_empty() {
        let (part, name) = if q.is_empty() {
            ("tag", tag)
        } else {
            ("search", q)
        };
        if matches!(name, "." | "..") {
            return Err(DENIED.into());
        }
        format!("{SITE}/{part}/{}/{suffix}", encode(name))
    } else if mode == "search" && !sort.is_empty() {
        format!("{SITE}/sort/{sort}.html")
    } else if n == 1 {
        format!("{SITE}/")
    } else {
        format!("{SITE}/page/{n}/")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for row in doc.select("div.item")? {
        let path = href(&row.select_first("a.tile[href]")?.ok_or(BAD)?)?;
        validate(&path)?;
        let src =
            attr(&row, "img.item-img", "data-original")?.or(attr(&row, "img.item-img", "src")?);
        books.push(book(
            &path,
            &field(&row, ".item-link-text")?.ok_or(BAD)?,
            src.as_deref(),
        )?);
    }
    let has_next_page = books.len() >= 24 && (sort.is_empty() || !q.is_empty() || !tag.is_empty());
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let title = field(&doc, "title")?.ok_or(BAD)?;
    let genres: Vec<_> = doc
        .select(".content a[href*='/tag/']")?
        .iter()
        .map(Node::text)
        .collect();
    Ok(BookDetails {
        key,
        title: title.split(" - 绅士会所").next().ok_or(BAD)?.into(),
        author: genres.first().cloned(),
        genres,
        description: None,
        cover_url: cover(
            attr(
                &doc,
                ".content img.post-item-img[data-original]",
                "data-original",
            )?
            .as_deref(),
        ),
        status: Some(
            if path.starts_with("r18/") {
                "Completed"
            } else {
                "Ongoing"
            }
            .into(),
        ),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::oneshot::chapters(path, n, "章节 1")
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    crate::oneshot::gallery(path, "title", ".content a.gallery-item[href]", "href")
}
