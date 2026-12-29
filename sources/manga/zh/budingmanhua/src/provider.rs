use crate::{ALIASES, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATE: Select<'static> = Select {
    id: "cate",
    label: "题材",
    options: &[
        ("全部", ""),
        ("恐怖", "恐怖"),
        ("科幻", "科幻"),
        ("悬疑", "悬疑"),
        ("真人", "真人"),
        ("穿越", "穿越"),
        ("战争", "战争"),
        ("后宫", "后宫"),
        ("霸总", "霸总"),
        ("搞笑", "搞笑"),
        ("生活", "生活"),
        ("恋爱", "恋爱"),
        ("校园", "校园"),
        ("修真", "修真"),
        ("玄幻", "玄幻"),
        ("热血", "热血"),
    ],
};
const AREA: Select<'static> = Select {
    id: "area",
    label: "地区",
    options: &[("全部", ""), ("韩漫", "3"), ("日漫", "2"), ("国漫", "1")],
};
const END: Select<'static> = Select {
    id: "end",
    label: "进度",
    options: &[("全部", ""), ("连载", "2"), ("完结", "1")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATE.definition(), AREA.definition(), END.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manhua/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(page) = linked_series(
        q,
        ALIASES,
        "manhua/",
        "a.view-fix-bottom-bar-item[href^='/manhua/']",
    )? {
        return Ok(page);
    }
    if !q.is_empty() {
        if n == 1 {
            let doc = document(&format!("{SITE}/search?keyword={}", encode(q)))?;
            for a in doc.select("div.book-list-cover a")? {
                let path = href(&a)?;
                validate(&path)?;
                books.push(book(
                    &path,
                    &a.attr("title").ok_or(BAD)?,
                    attr(&a, "img", "data-original")?.as_deref(),
                )?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut params = vec![];
    if mode == "search" {
        for choice in [CATE, AREA, END] {
            if let Some(value) = choice.selected(filters)?.filter(|s| !s.is_empty()) {
                params.push(format!("{}={}", choice.id, encode(value)));
            }
        }
    }
    params.push(format!("page={n}"));
    let doc = document(&format!("{SITE}/booklist?{}", params.join("&")))?;
    for item in doc.select("ul.manga-list-2 li")? {
        let link = item.select_first("p.manga-list-2-title a")?.ok_or(BAD)?;
        let path = href(&link)?;
        validate(&path)?;
        let src = attr(&item, "img.manga-list-2-cover-img", "src")?;
        books.push(book(&path, &link.text(), src.as_deref())?);
    }
    let more = doc
        .select_first("ul.pagination li:last-child a[href*='page=']")?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    for row in doc.select("p.detail-main-info-author")? {
        if row.text().contains("地区") {
            genres.extend(field(&row, "a")?);
        }
    }
    genres.extend(
        doc.select("p.detail-main-info-class a")?
            .iter()
            .map(Node::text),
    );
    Ok(BookDetails {
        key,
        title: field(&doc, "p.detail-main-info-title")?.ok_or(BAD)?,
        cover_url: cover(attr(&doc, "div.detail-main-cover img", "data-original")?.as_deref()),
        author: None,
        status: None,
        genres,
        description: field(&doc, "p.detail-desc")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc
            .select("#detail-list-select a.chapteritem")?
            .iter()
            .rev()
        {
            let route = href(a)?;
            work_path(&route, "chapter/")?;
            chapters.push(chapter(path, &route, &a.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let base = format!("{SITE}/{id}");
    let mut url = base.clone();
    let mut seen = std::collections::BTreeSet::new();
    let mut urls = vec![];
    loop {
        if seen.len() >= 8 || !seen.insert(url.clone()) {
            return Err(LIMIT.into());
        }
        let doc = document(&url)?;
        for img in doc.select("div.readForm img")? {
            urls.push(image(SITE, &img.attr("data-original").ok_or(BAD)?)?);
        }
        let Some(next) = attr(&doc, "a.view-bottom-bar-item[title='下一页'][href]", "href")?
        else {
            break;
        };
        url = if next.starts_with('?') {
            format!("{base}{next}")
        } else {
            image(SITE, &next)?
        };
        if url.split('?').next() != Some(base.as_str()) {
            return Err(DENIED.into());
        }
    }
    Ok(Images::Direct(urls))
}
