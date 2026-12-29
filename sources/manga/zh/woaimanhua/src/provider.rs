use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TAG: Select<'static> = Select {
    id: "tag",
    label: "题材",
    options: &[
        ("全部", "全部"),
        ("恋爱", "恋爱"),
        ("古风", "古风"),
        ("校园", "校园"),
        ("奇幻", "奇幻"),
        ("大女主", "大女主"),
        ("治愈", "治愈"),
        ("穿越", "穿越"),
        ("励志", "励志"),
        ("爆笑", "爆笑"),
        ("萌系", "萌系"),
        ("玄幻", "玄幻"),
        ("日常", "日常"),
        ("都市", "都市"),
        ("彩虹", "彩虹"),
        ("灵异", "灵异"),
        ("悬疑", "悬疑"),
        ("少年", "少年"),
    ],
};
const AREA: Select<'static> = Select {
    id: "area",
    label: "地区",
    options: &[
        ("全部", "-1"),
        ("国产漫画", "1"),
        ("日本漫画", "2"),
        ("韩国漫画", "3"),
        ("欧美漫画", "5"),
        ("其他漫画", "7"),
        ("日韩小说", "8"),
    ],
};
const END: Select<'static> = Select {
    id: "end",
    label: "进度",
    options: &[
        ("全部", "-1"),
        ("最新", "last"),
        ("连载中", "0"),
        ("已完结", "1"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![TAG.definition(), AREA.definition(), END.definition()]
}

#[path = "../../../../../templates/mihon_regional/booklist.rs"]
mod links;
pub use links::validate;

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if mode == "popular" || !q.is_empty() {
        if n > 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        if let Some(page) = links::from_link(q, &["woimh.com"])? {
            return Ok(page);
        }
        let (url, selector) = if mode == "popular" {
            (format!("{SITE}/rank"), "#rankList_2 > a")
        } else {
            (
                format!("{SITE}/search?keyword={}", encode(q)),
                "ul.book-list div.book-list-cover a",
            )
        };
        for a in document(&url)?.select(selector)? {
            let path = href(&a)?;
            validate(&path)?;
            books.push(book(
                &path,
                &a.attr("title").ok_or(BAD)?,
                attr(&a, "img", "data-original")?.as_deref(),
            )?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let (tag, area, status) = if mode == "latest" {
        ("全部", "-1", "last")
    } else {
        (
            TAG.selected(filters)?.unwrap_or("全部"),
            AREA.selected(filters)?.unwrap_or("-1"),
            END.selected(filters)?.unwrap_or("-1"),
        )
    };
    let end = if status == "last" {
        "-1&last=1"
    } else {
        status
    };
    let url = format!(
        "{SITE}/booklist?tag={}&area={area}&end={end}&page={n}",
        encode(tag)
    );
    let doc = document(&url)?;
    for item in doc.select("li")? {
        if item.select_first("div.manga-list-2-cover")?.is_none() {
            continue;
        }
        let path = href(&item.select_first("p.manga-list-2-title a")?.ok_or(BAD)?)?;
        validate(&path)?;
        let title = field(&item, "p.manga-list-2-title")?.ok_or(BAD)?;
        books.push(book(
            &path,
            &title,
            attr(&item, "img", "data-original")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("a.paginate-btn[title='下一页']")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    genres.extend(links::information(&doc, "地区")?);
    genres.extend(
        doc.select("p.detail-main-info-class a")?
            .iter()
            .map(Node::text),
    );
    let mut lines = vec![];
    lines.extend(field(&doc, "p.detail-desc")?);
    lines.extend(links::information(&doc, "别名")?);
    Ok(BookDetails {
        key,
        title: field(&doc, "p.detail-main-info-title")?.ok_or(BAD)?,
        author: links::information(&doc, "作者")?,
        genres,
        cover_url: cover(attr(&doc, "div.detail-main-cover img", "src")?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        status: field(&doc, "span.detail-list-title-1")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for item in doc.select("#detail-list-select li")?.iter().rev() {
            if item.select_first("img.detail-list-3-info-right")?.is_some() {
                continue;
            }
            let Some(link) = item.select_first("a.chapteritem")? else {
                continue;
            };
            let id = href(&link)?;
            work_path(&id, "chapter/")?;
            chapters.push(chapter(path, &id, &link.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("div.readForm img")? {
        let src = img.attr("src").ok_or(BAD)?;
        urls.push(image(SITE, src.strip_prefix("http:").unwrap_or(&src))?);
    }
    Ok(Images::Direct(urls))
}
