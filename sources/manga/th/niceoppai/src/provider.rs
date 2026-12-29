use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order By เรียกตาม",
    options: &[
        ("Name (A-Z)", "name-az"),
        ("Name (Z-A)", "name-za"),
        ("Last Updated", "last-updated"),
        ("Oldest Updated", "oldest-updated"),
        ("Most Popular", "most-popular"),
        ("Most Popular (Weekly)", "most-popular-weekly"),
        ("Most Popular (Monthly)", "most-popular-monthly"),
        ("Least Popular", "least-popular"),
        ("Last Added", "last-added"),
        ("Early Added", "early-added"),
        ("Top Rating", "top-rating"),
        ("Lowest Rating", "lowest-rating"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![ORDER.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.trim_end_matches('/') == "manga_list" {
        return Err(DENIED.into());
    }
    work_path(path, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    for prefix in [SITE, "https://niceoppai.net"] {
        if let Some(raw) = q.strip_prefix(&format!("{prefix}/")) {
            let id = raw.split('/').next().ok_or(BAD)?;
            let path = format!("{id}/");
            validate(&path)?;
            return Ok(one_book(details(&path)?));
        }
    }
    let sort = match mode {
        "popular" => "most-popular-monthly",
        "latest" => "last-updated",
        _ => ORDER.selected(filters)?.unwrap_or("name-az"),
    };
    let search = if q.is_empty() {
        "all/any".to_owned()
    } else if matches!(q, "." | "..") {
        return Err(UNSUPPORTED.into());
    } else {
        format!("search/{}", encode(q))
    };
    let doc = document(&format!("{SITE}/manga_list/{search}/{sort}/{n}"))?;
    let mut books = vec![];
    for row in doc.select("div.fcard")? {
        let Some(link) = row.select_first("a.fcard__title")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            &link.text(),
            attr(&row, "img.cover__img", "src")?.as_deref(),
        )?);
    }
    let has_next_page = doc
        .select("ul.pgg li a")?
        .iter()
        .any(|a| a.text() == "Next");
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc.select_first("div.series__info")?.ok_or(BAD)?;
    let mut author = None;
    let mut status = None;
    for fact in info.select("div.fact")? {
        match field(&fact, "span")?.as_deref() {
            Some("ผู้แต่ง") => author = field(&fact, "b a")?,
            Some("สถานะ") => status = field(&fact, "b")?,
            _ => {}
        }
    }
    Ok(BookDetails {
        key,
        author,
        status,
        title: field(&info, "h1")?.ok_or(BAD)?,
        description: field(&info, "p.series__syn")?,
        genres: info
            .select("div.series__genres a.chip--genre")?
            .iter()
            .map(Node::text)
            .collect(),
        cover_url: cover(attr(&doc, "div.series__cover img.cover__img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut doc = document(&format!("{SITE}/{path}"))?;
    let mut more = false;
    let mut next = None;
    for link in doc.select("ul.pgg li a")? {
        let Ok(page) = link.text().parse::<u32>() else {
            continue;
        };
        if page == n {
            next = Some(image(SITE, &link.attr("href").ok_or(BAD)?)?);
        }
        more |= page > n;
    }
    if n > 1 {
        let url = next.ok_or(BAD)?;
        if !url.starts_with(&format!("{SITE}/{}/", path.trim_end_matches('/'))) {
            return Err(DENIED.into());
        }
        doc = document(&url)?;
    }
    let mut chapters = vec![];
    for link in doc.select("a.chrow")? {
        let raw = link.attr("data-ch").ok_or(BAD)?;
        let num = raw.trim_start_matches(|c: char| !c.is_ascii_digit());
        let end = num
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(num.len());
        let number = if end == 0 { &raw } else { &num[..end] };
        let mut title = format!("ตอนที่ {number}");
        if let Some(label) = field(&link, "div.chrow__t")?.filter(|s| s != number) {
            title.push_str(&format!(" - {label}"));
        }
        chapters.push(chapter(path, &href(&link)?, &title, number.parse().ok())?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: more,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "#image-container > center > img", &["src"], false)
}
