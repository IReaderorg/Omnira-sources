use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "分类",
    options: &[
        ("全部", "all"),
        ("正妹", "正妹"),
        ("恋爱", "恋爱"),
        ("出版漫画", "出版漫画"),
        ("肉慾", "肉慾"),
        ("浪漫", "浪漫"),
        ("大尺度", "大尺度"),
        ("巨乳", "巨乳"),
        ("有夫之婦", "有夫之婦"),
        ("女大生", "女大生"),
        ("狗血劇", "狗血劇"),
        ("同居", "同居"),
        ("好友", "好友"),
        ("調教", "調教"),
        ("动作", "动作"),
        ("後宮", "後宮"),
        ("不倫", "不倫"),
        ("3D", "3D"),
        ("校園", "校園"),
        ("耽美", "耽美"),
        ("日漫", "日漫"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "排序",
    options: &[("按时间", "time"), ("按热度", "hits")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "状态",
    options: &[
        ("全部", "all"),
        ("已完结", "completed"),
        ("连载中", "serialized"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition(), ORDER.definition(), STATUS.definition()]
}

#[path = "../../../../../templates/mihon_regional/qtcms.rs"]
mod reader_layout;
pub use reader_layout::{chapters, images};

const INDEX: &str = "#mh-chapter-list-ol-0 li a";
const NUMBERED: bool = true;

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comic/")?;
    path.strip_suffix(".html")
        .map(|_| ())
        .ok_or_else(|| DENIED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/comic/")) {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    if mode != "search" {
        if n == 1 {
            let section = if mode == "latest" {
                "update"
            } else {
                "ranking"
            };
            let doc = document(&format!("{SITE}/{section}"))?;
            for item in doc.select("div.itemBox")? {
                let a = item.select_first("a.title")?.ok_or(BAD)?;
                let path = href(&a)?;
                validate(&path)?;
                let title = a
                    .attr("title")
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| a.text());
                books.push(book(
                    &path,
                    &title,
                    attr(&item, "img[src]", "src")?.as_deref(),
                )?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut url = if q.is_empty() {
        let genre = encode(GENRE.selected(filters)?.unwrap_or("all"));
        let order = ORDER.selected(filters)?.unwrap_or("time");
        let status = STATUS.selected(filters)?.unwrap_or("all");
        format!("{SITE}/comics/{genre}/ob/{order}/st/{status}")
    } else {
        format!("{SITE}/search/{}", encode(q))
    };
    if n > 1 {
        url.push_str(&format!("/page/{n}"));
    }
    let doc = document(&url)?;
    let mut seen = std::collections::BTreeSet::new();
    for item in doc.select("ul.col_3_1 > li")? {
        let Some(a) = item
            .select_first("a.ImgA")?
            .or(item.select_first("a[href^='/comic/']")?)
        else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let title = a
            .attr("title")
            .filter(|s| !s.is_empty())
            .or(field(&item, "a.txtA")?)
            .unwrap_or_else(|| item.text());
        let src = attr(&item, "source[srcset]", "srcset")?.or(attr(&item, "img[src]", "src")?);
        books.push(book(
            &path,
            &title,
            src.as_deref().and_then(|s| s.split_whitespace().next()),
        )?);
    }
    let more =
        field(&doc, "div.pagination-wrap li:last-child a")?.is_some_and(|s| s.starts_with("..."));
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for item in doc.select("div.sub_r > p.txtItme")? {
        if item
            .select_first("a[href^='/comics/'], span.date")?
            .is_none()
            && !item.text().is_empty()
        {
            author = Some(item.text());
            break;
        }
    }
    let title = field(&doc, "h1")?
        .ok_or(BAD)?
        .trim_matches(['《', '》'])
        .to_owned();
    let state = field(&doc, "span.date")?.unwrap_or_default();
    let status = ["连载中", "已完结"]
        .into_iter()
        .find(|v| state.contains(*v))
        .map(str::to_owned);
    Ok(BookDetails {
        key,
        title,
        author,
        status,
        cover_url: cover(attr(&doc, "div.pic img", "src")?.as_deref()),
        genres: doc
            .select("p.txtItme a[href^='/comics/']")?
            .iter()
            .map(Node::text)
            .collect(),
        description: field(&doc, "p.txtDesc")?
            .map(|s| s.trim_start_matches("介绍:").trim().to_owned()),
    })
}
