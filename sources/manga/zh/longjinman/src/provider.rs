use crate::{ALIASES, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "分类",
    options: &[
        ("全部", "all"),
        ("韩漫", "韩漫"),
        ("日漫", "日漫"),
        ("3D漫画", "3D漫画"),
        ("美女", "美女"),
        ("单本", "单本"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "进度",
    options: &[
        ("全部", "all"),
        ("已完结", "completed"),
        ("更新中", "serialized"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "排序",
    options: &[("按阅读", "hits"), ("按时间", "time")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        CATEGORY.definition(),
        STATUS.definition(),
        SORT.definition(),
    ]
}

#[path = "../../../../../templates/mihon_regional/qtcms.rs"]
mod reader_layout;
pub use reader_layout::{chapters, images};

const INDEX: &str = "a.module-play-list-link";
const NUMBERED: bool = false;

pub fn validate(path: &str) -> ResultOf<()> {
    let code = path
        .strip_prefix("manhua/")
        .and_then(|s| s.strip_suffix(".html"))
        .ok_or(DENIED)?;
    decimal(code).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = ALIASES.iter().find_map(|site| {
        q.strip_prefix(*site)
            .and_then(|s| s.strip_prefix("/manhua/"))
    }) {
        let path = format!("manhua/{}.html", decimal(raw.trim_end_matches(".html"))?);
        return Ok(one_book(details(&path)?));
    }
    let (route, term, sort, status) = match mode {
        "popular" => ("bookcata", "all", "hits", "all"),
        "latest" => ("bookcata", "all", "time", "all"),
        _ => {
            let sort = SORT.selected(filters)?.unwrap_or("hits");
            let status = STATUS.selected(filters)?.unwrap_or("all");
            if q.is_empty() {
                (
                    "bookcata",
                    CATEGORY.selected(filters)?.unwrap_or("all"),
                    sort,
                    status,
                )
            } else {
                ("search", q, sort, status)
            }
        }
    };
    let url = format!(
        "{SITE}/{route}/{}/ob/{sort}/st/{status}/page/{n}",
        encode(term)
    );
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("a.module-poster-item")? {
        let path = href(&card)?;
        validate(&path)?;
        let title = field(&card, ".module-poster-item-title")?.ok_or(BAD)?;
        books.push(book(
            &path,
            &title,
            attr(&card, "img", "data-original")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("#page a[title='下一页']")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first(".module-info-main")?.ok_or(BAD)?;
    let mut authors = vec![];
    let mut status = None;
    for row in info.select(".module-info-item")? {
        match field(&row, ".module-info-item-title")?.as_deref() {
            Some("作者：") => authors.extend(
                row.select(".module-info-item-content a")?
                    .iter()
                    .map(Node::text)
                    .filter(|s| s != "不知名作者"),
            ),
            Some("更新：") => {
                status = field(&row, ".module-info-item-content")?
                    .and_then(|s| s.split_whitespace().next().map(str::to_owned))
            }
            _ => {}
        }
    }
    let title = field(&info, ".module-info-heading h1")?
        .ok_or(BAD)?
        .trim_matches(['《', '》'])
        .to_owned();
    Ok(BookDetails {
        key,
        title,
        status,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        genres: info
            .select(".module-info-tag-link a")?
            .iter()
            .map(Node::text)
            .collect(),
        description: field(&info, ".module-info-introduction-content")?,
        cover_url: cover(attr(&doc, ".module-info-poster img", "data-original")?.as_deref()),
    })
}
