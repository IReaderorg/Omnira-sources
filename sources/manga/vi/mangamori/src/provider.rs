//! Keiyoushi MangaMori.kt and Dto.kt. Keep VietSub and Raw independent.
//! Only directly published images with no protected mapping are supported.
use crate::{SITE, next::props, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
pub fn filters() -> Vec<FilterDef> {
    vec![]
}
pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen/")?;
    if path.ends_with('/') {
        return Err(DENIED.into());
    }
    Ok(())
}

fn series(raw: &str) -> ResultOf<String> {
    let path = local_path(raw)?;
    let slug = path
        .strip_prefix("truyen/")
        .and_then(|v| v.split('/').next())
        .ok_or(DENIED)?;
    let key = format!("truyen/{slug}");
    validate(&key)?;
    Ok(key)
}
pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1 && mode == "popular" {
        let doc = document(&format!("{SITE}/"))?;
        let mut seen = std::collections::BTreeSet::new();
        for a in doc.select("a.group.block.h-full[href^='/truyen/']")? {
            let Some(title) = field(&a, "h3")? else {
                continue;
            };
            let path = series(&a.attr("href").ok_or(BAD)?)?;
            if seen.insert(path.clone()) {
                let mut card = book(&path, &title, attr(&a, "img", "src")?.as_deref())?;
                card.author = field(&a, "h3 + *")?;
                books.push(card);
            }
        }
    } else if n == 1 && !q.is_empty() {
        if q.contains("://") {
            return Ok(one_book(details(&series(q)?)?));
        }
        let data = xhr_json(&format!("{SITE}/api/search?q={}", encode(q)))?;
        for row in array(&data["data"])? {
            let path = format!("truyen/{}", required(&row["slug"])?);
            validate(&path)?;
            let mut card = book(&path, required(&row["title"])?, row["thumbnail"].as_str())?;
            card.author = row["author"].as_str().map(str::to_owned);
            books.push(card);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut status = None;
    for el in doc.select("span")? {
        status = match el.text().trim().to_lowercase().as_str() {
            "đang tiến hành" => Some("Ongoing".into()),
            "hoàn thành" => Some("Completed".into()),
            _ => continue,
        };
        break;
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "h1")?.ok_or(BAD)?,
        author: field(&doc, "h1 + * span:last-child")?,
        genres: vec![],
        status,
        cover_url: cover(attr(&doc, "meta[property='og:image']", "content")?.as_deref()),
        description: if field(&doc, "h2")?.as_deref() == Some("Nội dung") {
            field(&doc, "h2 + p")?
        } else {
            None
        },
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut rows = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        publication.title = Some(field(&doc, "h1")?.ok_or(BAD)?);
        let data = props(&doc, |v| {
            v["chapters"].is_array() && v["rawChapters"].is_array()
        })?;
        for (key, mode, label) in [("chapters", "vi", "VietSub"), ("rawChapters", "raw", "Raw")] {
            for part in array(&data[key])? {
                if part.get("isLocked").is_some_and(|v| v != false) {
                    continue;
                }
                let number = part["chapterNumber"]
                    .as_f64()
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .ok_or(BAD)?;
                let mut title = format!("Ch. {number} ({label})");
                if let Ok(name) = required(&part["title"]) {
                    title.push_str(" - ");
                    title.push_str(name)
                }
                let item = chapter(
                    path,
                    &format!("{mode}/{number}"),
                    &title,
                    Some(number as f32),
                )?;
                publication.credit(&item, Some(label));
                rows.push((
                    number,
                    item,
                    part["createdAt"].as_str().unwrap_or_default().to_owned(),
                ));
            }
        }
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut chapters, dates): (Vec<_>, Vec<_>) =
        rows.into_iter().map(|(_, item, date)| (item, date)).unzip();
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (mode, number) = id.split_once('/').ok_or(DENIED)?;
    let suffix = match mode {
        "raw" => "?mode=raw",
        "vi" => "",
        _ => return Err(DENIED.into()),
    };
    let doc = document(&format!("{SITE}/{path}/{number}{suffix}"))?;
    // The DTO allows either map field to be absent on direct chapters.
    let data = props(&doc, |v| v["chapter"]["pages"].is_array()).map_err(|_| UNSUPPORTED)?;
    if data["chapter"]
        .get("chapterNumber")
        .is_some_and(|v| v.as_f64() != number.parse().ok())
        || data["chapter"].get("isLocked").is_some_and(|v| v != false)
    {
        return Err(DENIED.into());
    }
    if !data["encryptedMap"].is_null() || !data["mapNonce"].is_null() {
        return Err(UNSUPPORTED.into());
    }
    let mut urls = std::collections::BTreeMap::new();
    for page in array(&data["chapter"]["pages"])? {
        if page.get("isScrambled").is_some_and(|v| v != false)
            || !page["scrambleRows"].is_null()
            || !page["scrambleCols"].is_null()
        {
            return Err(UNSUPPORTED.into());
        }
        let order = page["pageOrder"].as_u64().ok_or(BAD)?;
        if urls
            .insert(order, image(SITE, required(&page["imageUrl"])?)?)
            .is_some()
        {
            return Err(BAD.into());
        }
    }
    if urls.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(urls.into_values().collect()))
}
