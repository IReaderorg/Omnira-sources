use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genres".into(),
        label: "Tag".into(),
    }]
}

fn thumbnail(el: &Node, selector: &str) -> ResultOf<Option<String>> {
    let src = attr(el, selector, "data-src")?.or(attr(el, selector, "src")?);
    Ok(src.map(|url| {
        if let Some((stem, ext @ ("jpg" | "jpeg" | "png" | "webp"))) = url.rsplit_once('.')
            && let Some((path, size)) = stem.rsplit_once('-')
            && let Some((w, h)) = size.split_once('x')
            && w.parse::<u32>().is_ok()
            && h.parse::<u32>().is_ok()
        {
            return format!("{path}.{ext}");
        }
        url
    }))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-tranh/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen-tranh/")) {
        let path = format!(
            "truyen-tranh/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let (url, cards, names) = match mode {
        "popular" => (
            format!("{SITE}/truyen-tranh"),
            "#total-tab-content .comic-item",
            "a.comic-name",
        ),
        "latest" => (
            format!("{SITE}/danh-sach-chuong-moi-cap-nhat?page={n}"),
            ".home__lg-book .book-vertical__item",
            ".book__lg-title a",
        ),
        _ => {
            let mut url = format!("{SITE}/tim-kiem?page={n}&comic_type=1");
            if !q.is_empty() {
                url.push_str(&format!("&s={}", encode(q)));
            }
            let tags = filter_text(filters, "genres");
            if !tags.is_empty() {
                let form = document(&format!("{SITE}/tim-kiem"))?;
                let options = form.select("select[name='genres[]'] option[value]")?;
                for tag in tags.split(',').map(str::trim) {
                    let option = options
                        .iter()
                        .find(|a| a.text() == tag || a.attr("value").as_deref() == Some(tag))
                        .ok_or(UNSUPPORTED)?;
                    let id = option.attr("value").filter(|v| !v.is_empty()).ok_or(BAD)?;
                    url.push_str(&format!("&genres%5B%5D={}", encode(&id)));
                }
            }
            (
                url,
                "table.book__list tr.book__list-item",
                "td.book__list-name a",
            )
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for card in doc.select(cards)? {
        let Some(title) = field(&card, names)? else {
            continue;
        };
        for a in card.select("a[href*='/truyen-tranh/']")? {
            let path = href(&a)?;
            if validate(&path).is_err() {
                continue;
            }
            if seen.insert(path.clone()) {
                books.push(book(&path, &title, thumbnail(&card, "img")?.as_deref())?);
            }
            break;
        }
    }
    Ok(BookPage {
        books,
        has_next_page: mode != "popular"
            && doc.select_first("ul.pagination a[rel=next]")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let area = doc.select_first(".book__detail-container, .book__detail-contain, .comic-info")?;
    let el = area.as_ref().unwrap_or(&doc);
    let mut author = field(el, ".comic-author a, .comic-author")?;
    let mut status = field(&doc, ".comic-status-detail, .comic-status")?;
    for row in el.select(".book__detail-text")? {
        let text = row.text();
        if let Some(v) = text.trim().strip_prefix("Tác giả:") {
            author = Some(v.trim().to_string());
        }
        if let Some(v) = text.trim().strip_prefix("Tình trạng:") {
            status = Some(v.trim().to_string());
        }
    }
    let mut description = field(
        &doc,
        "#intro-tab-content, #comic-intro, .tab-content .tab-pane.active",
    )?;
    for a in doc.select("a[role=tab][href^='#']")? {
        if a.text().to_uppercase().contains("GIỚI THIỆU") {
            let pane = a.attr("href").ok_or(BAD)?;
            if pane.len() > 1
                && pane[1..]
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            {
                description = field(&doc, &pane)?.or(description);
            }
        }
    }
    let names = ".book__detail-name, .comic-name-detail, .comic-name";
    Ok(BookDetails {
        key,
        title: field(el, names)?.or(field(&doc, names)?).ok_or(BAD)?,
        author,
        status,
        description,
        genres: el
            .select("a[href*='/the-loai/']")?
            .iter()
            .map(|a| a.text())
            .collect(),
        cover_url: cover(
            thumbnail(
                el,
                ".book__detail-image img[alt], .comic-image img[alt], img[alt]",
            )?
            .as_deref(),
        ),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut items = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let mut rows = doc.select("table.list-chapter tbody tr, table.list-chapter__container tbody tr, .chapter-list-inner tr, tr.sort-item")?;
        if rows.is_empty() {
            rows = doc.select("table tr")?;
        }
        for row in rows {
            let Some(name) = field(&row, "td.list-chapter__name a, td:first-child a")? else {
                continue;
            };
            let Some(a) = row.select_first("a[href*='/chap'], a[href*='/chuong']")? else {
                continue;
            };
            let id = href(&a)?;
            if id.starts_with("un-lock/") {
                continue;
            }
            let order = row
                .attr("data-order")
                .and_then(|s| s.parse::<u32>().ok())
                .or_else(|| {
                    id.split('/').find_map(|s| {
                        let (kind, num) = s.split_once('-')?;
                        if !matches!(kind, "chap" | "chuong" | "chapter") {
                            return None;
                        }
                        num.split(|c: char| !c.is_ascii_digit())
                            .next()?
                            .parse()
                            .ok()
                    })
                })
                .unwrap_or(0);
            items.push((std::cmp::Reverse(order), chapter(path, &id, &name, None)?));
        }
        // Some releases expose the chapter list as direct anchors in a chapter
        // container rather than table rows. Keep this fallback scoped to those
        // containers so navigation and unrelated links cannot become chapters.
        if items.is_empty() {
            for a in doc.select(
                "table.list-chapter a[href], table.list-chapter__container a[href], .chapter-list-inner a[href]",
            )? {
                let id = href(&a)?;
                if id.starts_with("un-lock/")
                    || !(id.contains("/chap") || id.contains("/chuong"))
                {
                    continue;
                }
                let name = a.text();
                if name.trim().is_empty() {
                    continue;
                }
                let order = id
                    .split('/')
                    .find_map(|s| {
                        let (kind, num) = s.split_once('-')?;
                        if !matches!(kind, "chap" | "chuong" | "chapter") {
                            return None;
                        }
                        num.split(|c: char| !c.is_ascii_digit())
                            .next()?
                            .parse::<u32>()
                            .ok()
                    })
                    .unwrap_or(0);
                items.push((std::cmp::Reverse(order), chapter(path, &id, &name, None)?));
            }
        }
    }
    items.sort_by_key(|entry| entry.0);
    let mut seen = std::collections::BTreeSet::new();
    let chapters = items
        .into_iter()
        .map(|(_, item)| item)
        .filter(|item| seen.insert(item.key.clone()))
        .collect();
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("#view-chapter img, #chapter-content img, .chapter-content img, .reading-content img, .content-chapter img, .box-chapter-content img")? {
        if let Some(src) = img.attr("data-src").filter(|s| !s.is_empty()).or_else(|| img.attr("src"))
            && !src.starts_with("data:image") && !src.is_empty() {
            urls.push(image(SITE, &src)?);
        }
    }
    Ok(Images::Direct(urls))
}
