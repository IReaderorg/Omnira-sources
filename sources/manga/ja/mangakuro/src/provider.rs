use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        let path = format!("manga/{slug}");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = match mode {
        "popular" => format!("{SITE}/all-manga/{n}?sort=views"),
        "latest" => format!("{SITE}/all-manga/{n}?sort=latest-updated"),
        _ => format!("{SITE}/search/{n}?keyword={}", encode(q)),
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("div.story_item")? {
        let Some(link) = card.select_first("div.mg_name a")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link.text();
        let thumbnail = attr(&card, "img", "src")?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc.select_first("a[title='Last Page']")?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut authors = vec![];
    for a in doc.select("div:has(.lnr-user) + .info_value a[href*='/authors/']")? {
        let name = a.text();
        if !matches!(name.as_str(), "未詳" | "不明") && !authors.contains(&name) {
            authors.push(name);
        }
    }
    let mut genres = vec![];
    for a in doc.select("div.detail_listInfo a.genres-el")? {
        let g = a.text();
        if !genres.contains(&g) {
            genres.push(g);
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "div.detail_name > h1")?.ok_or(BAD)?,
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: field(&doc, "div:has(.lnr-leaf) + .info_value")?,
        description: field(&doc, ".detail_reviewContent")?,
        cover_url: cover(attr(&doc, ".detail_avatar img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "div.chapter_box .item a.chapter_num", |a| {
        Ok(a.text().trim_start_matches('#').trim().into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let chapter = format!("{SITE}/{id}");
    let doc = document(&chapter)?;
    let mut found = None;
    for script in doc.select("script")? {
        let raw = script.outer_html();
        let Some((_, rest)) = raw.split_once("CHAPTER_ID") else {
            continue;
        };
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let Some((id, _)) = value.split_once(';') else {
            continue;
        };
        found = Some(decimal(id.trim())?.to_owned());
        break;
    }
    let id = found.ok_or(BAD)?;
    let data = chapter_json(&format!("{SITE}/ajax/image/list/chap/{id}"), &chapter)?;
    if data["status"] != true {
        return Err(DENIED.into());
    }
    let fragment = Node::parse(required(&data["html"])?)?;
    let mut urls = vec![];
    for img in fragment.select("div.image_story img")? {
        urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
