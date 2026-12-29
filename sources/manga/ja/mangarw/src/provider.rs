use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "並び替え",
    options: &[
        ("最新更新", ""),
        ("今日のトップ", "views_day"),
        ("トップ週", "views_week"),
        ("トップ月", "views_month"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "ステータス",
    options: &[("すべて", ""), ("進行中", "1"), ("完了", "2")],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "タイプ",
    options: &[
        ("すべて", ""),
        ("漫画", "manga"),
        ("スマートーン", "smartoon"),
    ],
};
const ADULT: Select<'static> = Select {
    id: "adult",
    label: "18+ コンテンツ",
    options: &[("オフ", ""), ("オン", "true")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        TYPE.definition(),
        ADULT.definition(),
    ]
}

fn manga_id(path: &str) -> ResultOf<&str> {
    let (start, id) = path.rsplit_once('/').ok_or(DENIED)?;
    work_path(start, "manga/")?;
    decimal(id)
}

pub fn validate(path: &str) -> ResultOf<()> {
    manga_id(path).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut url = if mode == "popular" {
        format!("{SITE}/?page={n}")
    } else {
        format!("{SITE}/browse?page={n}")
    };
    if mode == "search" {
        if !q.is_empty() {
            url.push_str(&format!("&q={}", encode(q)));
        }
        for (key, value) in [
            ("sort", SORT.selected(filters)?),
            ("status", STATUS.selected(filters)?),
            ("type", TYPE.selected(filters)?),
            ("isAdult", ADULT.selected(filters)?),
        ] {
            if let Some(text) = value.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&{key}={text}"));
            }
        }
    }
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for link in doc.select("a[href^='/manga/']")? {
        let Ok(path) = href(&link) else { continue };
        let title = link
            .attr("title")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| link.text());
        if validate(&path).is_err() || title.is_empty() || !seen.insert(path.clone()) {
            continue;
        }
        let src = attr(&link, "img", "data-src")?.or(attr(&link, "img", "src")?);
        books.push(book(&path, &title, src.as_deref())?);
    }
    let has_next_page = doc
        .select_first(&format!("a[href*='page={}']", n + 1))?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        author: None,
        status: None,
        cover_url: cover(attr(&doc, "img[src*=covers]", "src")?.as_deref()),
        description: field(&doc, "div.description, p.synopsis")?,
        genres: doc
            .select("a[href*=genre]")?
            .iter()
            .map(Node::text)
            .collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/api/v1/chapters?id={}", manga_id(path)?))?;
        for option in doc.select("option[value]")? {
            let id = option.attr("value").ok_or(BAD)?;
            let label = option.text();
            let number = label
                .split_once('第')
                .and_then(|(_, s)| s.split_once('話'))
                .and_then(|(num, _)| num.parse().ok());
            chapters.push(chapter(path, decimal(&id)?, &label, number)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/read?id={}", decimal(id)?))?;
    let mut urls = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for img in doc.select("img[src*=mangabuzz], img[data-src*=mangabuzz]")? {
        let src = img
            .attr("data-src")
            .filter(|s| !s.is_empty())
            .or_else(|| img.attr("src"))
            .ok_or(BAD)?;
        let url = image(SITE, &src)?;
        if seen.insert(url.clone()) {
            urls.push(url);
        }
    }
    Ok(Images::Direct(urls))
}
