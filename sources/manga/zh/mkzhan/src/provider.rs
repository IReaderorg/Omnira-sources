use crate::{API, CDN, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;
#[path = "../../../../../templates/mihon_regional/chinese_serial.rs"]
mod serial;
pub use serial::validate;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "options".into(),
        label: "筛选（分类=选项，排序=选项）".into(),
    }]
}

fn options(raw: &str) -> ResultOf<String> {
    let mut params = String::new();
    if raw.is_empty() {
        return Ok(params);
    }
    let doc = document(&format!("{SITE}/category/"))?;
    let mut groups = vec![];
    if let Some(sort) = doc.select_first(".cate-container__title")? {
        groups.push(("排序".to_string(), sort));
    }
    for group in doc.select(".cate-col")? {
        let label = field(&group, ".cate-title")?.ok_or(BAD)?;
        groups.push((label.trim_end_matches('：').to_owned(), group));
    }
    let mut used = std::collections::BTreeSet::new();
    for pair in raw.split([',', '，']) {
        let (label, choice) = pair.split_once('=').ok_or(UNSUPPORTED)?;
        let (_, group) = groups
            .iter()
            .find(|(key, _)| key == label.trim())
            .ok_or(UNSUPPORTED)?;
        let item = group
            .select("a")?
            .into_iter()
            .find(|a| a.text().trim() == choice.trim())
            .ok_or(UNSUPPORTED)?;
        let href = item.attr("href").ok_or(BAD)?;
        if let Some((_, query)) = href.split_once('?')
            && let Some((name, value)) = query
                .split('&')
                .filter_map(|p| p.split_once('='))
                .find(|(k, _)| *k != "page")
        {
            if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || matches!(name, "page_num" | "page_size" | "keyword")
                || !used.insert(name.to_owned())
                || !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"%-_".contains(&b))
            {
                return Err(BAD.into());
            }
            params.push_str(&format!("&{name}={value}"));
        }
    }
    Ok(params)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(page) = serial::direct(q, "mkzhan.com")? {
        return Ok(page);
    }
    let (route, params) = match mode {
        "popular" => ("filter", "&order=1".into()),
        "latest" => ("filter", "&order=2".into()),
        _ if !q.is_empty() => ("keyword", format!("&keyword={}", encode_query_component(q))),
        _ => ("filter", options(filter_text(filters, "options"))?),
    };
    let response = xhr_json(&format!(
        "{API}/search/{route}/?page_num={n}&page_size=30{params}"
    ))?;
    let data = &response["data"];
    let mut books = vec![];
    if data.is_null() && route == "keyword" {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    for row in array(&data["list"])? {
        let id = decimal(required(&row["comic_id"])?)?;
        let mut item = book(id, required(&row["title"])?, None)?;
        item.cover_url = serial::thumbnail(row["cover"].as_str());
        books.push(item);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) * 30 < data["count"].as_u64().ok_or(BAD)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = serial::series(path)?;
    let info = doc.select_first(".de-info__box")?.ok_or(BAD)?;
    let mut genres = vec![];
    for row in info.select(".comic-status .text")? {
        if row.text().contains("题材")
            && let Some(tags) = field(&row, "b")?
        {
            genres.extend(tags.split_whitespace().map(str::to_owned));
        }
    }
    let src = attr(&info, ".de-info__cover img", "data-src")?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&info, ".comic-title")?.ok_or(BAD)?,
        author: field(&info, ".comic-author .name")?,
        genres,
        cover_url: serial::thumbnail(src.as_deref().and_then(|s| s.split('!').next())),
        description: field(&info, ".intro-total")?,
        status: field(&doc, ".de-chapter__title span")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let response = xhr_json(&format!("{API}/chapter/v1/?comic_id={path}"))?;
        for row in array(&response["data"])?.iter().rev() {
            if row["price"].as_i64() != Some(0) {
                continue;
            }
            let id = decimal(required(&row["chapter_id"])?)?;
            let mut item = chapter(path, id, required(&row["title"])?, None)?;
            item.date_upload = row["start_time"].as_i64().and_then(|s| s.checked_mul(1000));
            chapters.push(item);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let url = format!(
        "{API}/chapter/content/v1/?comic_id={path}&chapter_id={id}&format=1&quality=1&type=1"
    );
    let response = xhr_json(&url)?;
    if response["data"].is_null() {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for page in array(&response["data"]["page"])? {
        let src = required(&page["image"])?;
        let normalized = image(SITE, src.strip_prefix("http:").unwrap_or(src))?;
        let host = origin(&normalized)?;
        if normalized.contains('?') || !host.ends_with(".mkzcdn.com") {
            urls.push(normalized);
        } else {
            let path = normalized[host.len()..].split('!').next().ok_or(BAD)?;
            urls.push(format!("{CDN}{path}"));
        }
    }
    Ok(Images::Direct(urls))
}
