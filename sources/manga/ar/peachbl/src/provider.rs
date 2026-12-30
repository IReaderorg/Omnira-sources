use crate::{SITE, reader::*, shared::inputs};
use omnira_source_sdk::simple::encode_query_component;
use std::collections::BTreeSet;

inputs!(public, page, menu, parameter, shown, at, route, terms);

const SORT: Menu = Menu {
    id: "sort",
    label: "الترتيب",
    items: &[
        ("الأكثر مشاهدة", "most_viewed"),
        ("آخر تحديث", "latest_chapter"),
        ("أحدث إضافة", "latest_webtoon"),
        ("الأعلى تقييماً", "top_rated"),
        ("الأكثر فصولاً", "most_chapters"),
        ("أبجدياً", "title"),
        ("عشوائي", "random"),
    ],
};
const FILTERS: &[Menu] = &[
    Menu {
        id: "type",
        label: "النوع",
        items: &[
            ("الكل", ""),
            ("مانغا", "manga"),
            ("مانهوا", "manhwa"),
            ("مانها", "manha"),
            ("كوميكس", "comic"),
        ],
    },
    Menu {
        id: "status",
        label: "الحالة",
        items: &[
            ("الكل", ""),
            ("مكتمل", "completed"),
            ("مستمر", "ongoing"),
            ("متوقف", "stopped"),
        ],
    },
    Menu {
        id: "content",
        label: "المحتوى",
        items: &[("الكل", ""), ("آمن", "safe"), ("للكبار +18", "adult")],
    },
];

pub fn filters() -> Vec<FilterDef> {
    std::iter::once(SORT.definition())
        .chain(FILTERS.iter().map(Menu::definition))
        .collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "webtoon/")?;
    if path.trim_end_matches('/') == "webtoon" {
        return Err(DENIED.into());
    }
    Ok(())
}

fn parent(doc: &Node, url: &str) -> ResultOf<String> {
    let mut selected = None;
    for link in doc.select("a[href*='/webtoon/']")? {
        if link.select_first(".ch-back-meta")?.is_none() {
            continue;
        }
        let path = route(url, &link.attr("href").ok_or(BAD)?)?;
        validate(&path)?;
        if selected.as_ref().is_some_and(|previous| previous != &path) {
            return Err(DENIED.into());
        }
        selected = Some(path);
    }
    selected.ok_or_else(|| DENIED.into())
}

fn artwork(row: &Node, base: &str, selector: &str) -> ResultOf<Option<String>> {
    let Some(image) = row.select_first(selector)? else {
        return Ok(None);
    };
    for field in ["data-src", "src"] {
        if let Some(raw) = image.attr(field)
            && let Ok(url) = at(base, raw.trim())
            && let Some(url) = cover(Some(&url))
        {
            return Ok(Some(url));
        }
    }
    Ok(None)
}

pub fn catalog(mode: &str, query: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if query.contains("://") {
        if !query.starts_with(&format!("{SITE}/")) || query.contains(['?', '#']) {
            return Err(DENIED.into());
        }
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let mut path = local_path(query)?;
        if path.starts_with("chapter/") {
            work_path(&path, "chapter/")?;
            path = parent(&page(query)?, query)?;
        }
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/webtoon/");
    if n > 1 {
        url.push_str(&format!("page/{n}/"));
    }
    let sort = match mode {
        "latest" => "latest_chapter",
        "popular" => "most_viewed",
        _ => SORT.selected(filters)?,
    };
    parameter(&mut url, "sort", sort);
    if mode == "search" {
        if !query.is_empty() {
            parameter(&mut url, "q", query);
        }
        for filter in FILTERS {
            let option = filter.selected(filters)?;
            if !option.is_empty() {
                let key = match filter.id {
                    "type" => "type[]",
                    "status" => "status[]",
                    _ => "content",
                };
                parameter(&mut url, key, option);
            }
        }
    }
    let doc = page(&url)?;
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for card in doc.select("div.webtoon-card")? {
        let path = route(&url, &attr(&card, "a.cover-link", "href")?.ok_or(BAD)?)?;
        validate(&path)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let title = field(&card, ".title-text")?.ok_or(BAD)?;
        let mut item = book(&path, &title, None)?;
        item.cover_url = artwork(&card, &url, "img.cover-image")?;
        books.push(item);
    }
    let has_next_page = doc.select_first(".rf-pagination a.next")?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let url = format!("{SITE}/{path}");
    let doc = page(&url)?;
    let mut result = BookDetails {
        title: field(&doc, "h1.wt-title")?.ok_or(BAD)?,
        cover_url: artwork(&doc, &url, "img[fifulocal-featured]")?,
        key: url,
        description: field(&doc, ".wt-synopsis-body")?,
        genres: vec![],
        author: None,
        status: None,
    };
    for row in doc.select(".wt-detail-row")? {
        match field(&row, ".wt-detail-key")?.as_deref() {
            Some("التصنيفات") => result.genres = terms(&row, ".wt-detail-val a")?,
            Some("الكاتب") => result.author = field(&row, ".wt-detail-val")?,
            Some("الحالة") => result.status = field(&row, ".wt-detail-val")?,
            _ => {}
        }
    }
    Ok(result)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = Vec::new();
    if n == 1 {
        let url = format!("{SITE}/{path}");
        let doc = page(&url)?;
        let mut seen = BTreeSet::new();
        let mut dates = Vec::new();
        for link in doc.select("ul.chapter-list a.chapter-link")?.iter().rev() {
            if !shown(link)? || link.attr("aria-disabled").as_deref() == Some("true") {
                continue;
            }
            let id = route(&url, &link.attr("href").ok_or(BAD)?)?;
            work_path(&id, "chapter/")?;
            if id.trim_end_matches('/') == "chapter" {
                return Err(DENIED.into());
            }
            if !seen.insert(id.clone()) {
                continue;
            }
            let mut title = field(link, ".chapter-number")?.ok_or(BAD)?;
            let number = title.parse().ok();
            if let Some(kind) = field(link, ".chapter-type")? {
                title.push_str(&format!(" ({kind})"));
            }
            chapters.push(chapter(path, &id, &title, number)?);
            dates.push(
                field(link, ".chapter-date")?
                    .and_then(|raw| {
                        let mut parts = raw.split('.');
                        let (year, day, month) = (parts.next()?, parts.next()?, parts.next()?);
                        if parts.next().is_some() {
                            return None;
                        }
                        day_first(&format!("{day}.{month}.{year}"))
                    })
                    .unwrap_or_default(),
            );
        }
        upload_dates(&mut chapters, &dates);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

const AJAX: &str = "https://peach-bl.com/wp-admin/admin-ajax.php";

// Accept the page's JSON declaration only. A script cannot redirect the
// anonymous, per-chapter exchange to a different handler or a new server.
fn config(script: &str) -> ResultOf<Option<u64>> {
    let Some((_, tail)) = script.split_once("RAWI_IMG") else {
        return Ok(None);
    };
    let Some(value) = tail.trim_start().strip_prefix('=') else {
        return Ok(None);
    };
    let (raw, _) = value.split_once(';').ok_or(BAD)?;
    if raw.len() > 4096 {
        return Err(LIMIT.into());
    }
    let data: Value = serde_json::from_str(raw).map_err(|_| BAD)?;
    if !matches!(required(&data["ajax"])?, AJAX | "/wp-admin/admin-ajax.php") {
        return Err(DENIED.into());
    }
    data["cid"]
        .as_u64()
        .filter(|id| *id > 0)
        .map(Some)
        .ok_or_else(|| BAD.into())
}

fn public_reply(body: &Value) -> ResultOf<&Value> {
    let data = &body["data"];
    if data["code"] == "locked" || data["locked"] == true {
        return Err(DENIED.into());
    }
    if body["success"] != true || !data.is_object() {
        return Err("source.unavailable".into());
    }
    Ok(data)
}

fn chapter_pages(cid: u64) -> ResultOf<Images> {
    let first = form_query(
        &format!("{AJAX}?action=rawi_ch_token"),
        &format!("action=rawi_ch_token&chapter_id={cid}"),
    )?;
    let ticket = public_reply(&first)?;
    let expiry = ticket["exp"].as_u64().filter(|n| *n > 0).ok_or(BAD)?;
    let value = required(&ticket["t"])?;
    if value.len() > 512 || value.chars().any(char::is_control) {
        return Err(BAD.into());
    }
    let second = form_query(
        &format!("{AJAX}?action=rawi_ch_images"),
        &format!(
            "action=rawi_ch_images&chapter_id={cid}&exp={expiry}&t={}&refresh=0",
            encode_query_component(value)
        ),
    )?;
    let urls = array(&public_reply(&second)?["urls"])?;
    if urls.is_empty() {
        return Err(BAD.into());
    }
    if urls.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut pages = Vec::with_capacity(urls.len());
    for value in urls {
        let url = image(SITE, required(value)?)?;
        let path = local_path(&url)?;
        if !path.ends_with("/img.php") && path != "img.php" {
            return Err(DENIED.into());
        }
        pages.push(url);
    }
    // Nothing from the exchange is used as a chapter ID or cached by the
    // guest. The regional reader resolves one ephemeral image per selection.
    Ok(Images::Temporary(pages))
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    work_path(id, "chapter/")?;
    let url = format!("{SITE}/{id}");
    let doc = page(&url)?;
    let source = parent(&doc, &url)?;
    if source.trim_end_matches('/') != path.trim_end_matches('/') {
        return Err(DENIED.into());
    }
    let mut current = None;
    for script in doc.select("script:not([src])")? {
        if let Some(cid) = config(&script.text())?
            && current.replace(cid).is_some()
        {
            return Err(BAD.into());
        }
    }
    chapter_pages(current.ok_or(BAD)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accept_a_bounded_same_site_chapter_assignment() {
        assert_eq!(config("unrelated();"), Ok(None));
        assert_eq!(
            config(r#"const RAWI_IMG = {"cid":42,"ajax":"/wp-admin/admin-ajax.php"};"#),
            Ok(Some(42))
        );
        for item in [
            r#"RAWI_IMG = {"cid":0,"ajax":"/wp-admin/admin-ajax.php"};"#,
            r#"RAWI_IMG = {"cid":7,"ajax":"/other"};"#,
            r#"RAWI_IMG = {"cid":7,"ajax":"//external.invalid/wp-admin/admin-ajax.php"};"#,
            r#"RAWI_IMG = getData();"#,
        ] {
            assert!(config(item).is_err());
        }
    }
}
