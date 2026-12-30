//! YuriNeko.kt, Filters.kt, Dto.kt. Use the direct public document fallback.
//! Do not collect credentials, follow login redirects, execute scripts or
//! expand protected or proxied chapter URLs.
use crate::{API, CDN, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Mới cập nhật", "latest"),
        ("Lượt xem (Tất cả)", "views"),
        ("Lượt xem (Ngày)", "views_day"),
        ("Lượt xem (Tuần)", "views_week"),
        ("Lượt xem (Tháng)", "views_month"),
        ("Yêu thích (Tất cả)", "bookmarks"),
        ("Yêu thích (Ngày)", "bookmarks_day"),
        ("Yêu thích (Tuần)", "bookmarks_week"),
        ("Yêu thích (Tháng)", "bookmarks_month"),
    ],
};
pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition()]
}

fn manga(path: &str) -> ResultOf<&str> {
    let id = path.strip_prefix("manga/").ok_or(DENIED)?;
    if id.len() != 36
        || !id.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
    {
        return Err(DENIED.into());
    }
    Ok(id)
}
pub fn validate(path: &str) -> ResultOf<()> {
    manga(path).map(|_| ())
}
fn part_id(id: &str) -> ResultOf<&str> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(DENIED.into());
    }
    Ok(id)
}
fn thumbnail(row: &Value) -> Option<String> {
    let url = image(CDN, required(&row["thumbnailUrl"]).ok()?).ok()?;
    cover(Some(&url))
}
pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        let path = local_path(q)?;
        let id = path
            .strip_prefix("manga/")
            .and_then(|rest| rest.split('/').next())
            .ok_or(DENIED)?;
        return Ok(one_book(details(&format!("manga/{id}"))?));
    }
    let mut books = vec![];
    let popular = mode == "popular" && filters.is_empty();
    let query = if popular {
        if n != 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        "limit=10&sort=views".to_owned()
    } else if mode == "latest" && filters.is_empty() {
        format!("page={n}&limit=16&sort=latest")
    } else {
        let sort = SORT.selected(filters)?.unwrap_or("latest");
        let mut args = format!("page={n}&limit=20&sort={sort}");
        if !q.is_empty() {
            args.push_str(&format!("&search={}", encode(q)))
        }
        args
    };
    let data = xhr_json(&format!("{API}/mangas?{query}"))?;
    if !popular && data["page"] != n {
        return Err(BAD.into());
    }
    for item in array(&data["data"])? {
        if required(&item["type"])? == "NOVEL" {
            continue;
        }
        let path = format!("manga/{}", required(&item["id"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&item["title"])?,
            thumbnail(item).as_deref(),
        )?)
    }
    Ok(BookPage {
        books,
        has_next_page: !popular && data["lastPage"].as_u64().ok_or(BAD)? > u64::from(n),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let id = manga(path)?;
    let row = xhr_json(&format!("{API}/mangas/{id}"))?;
    if row.get("id").is_some_and(|v| v != id) || row["type"] == "NOVEL" {
        return Err(DENIED.into());
    }
    let names = |key: &str| {
        row[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| required(&item["name"]).ok().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let author = names("linkedAuthors").join(", ");
    let description = row["description"]
        .as_str()
        .map(|s| Node::parse(s).map(|doc| doc.text().trim().to_owned()))
        .transpose()?;
    let status = match row["status"].as_str() {
        Some("ONGOING") => Some("Ongoing".into()),
        Some("COMPLETED") => Some("Completed".into()),
        _ => None,
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.to_owned(),
        author: (!author.is_empty()).then_some(author),
        cover_url: thumbnail(&row),
        genres: names("tags"),
        description,
        status,
    })
}
fn label(row: &Value) -> ResultOf<String> {
    let name = required(&row["title"])
        .or_else(|_| required(&row["name"]))
        .ok();
    let Some(num) = required(&row["chapterNumber"]).ok() else {
        return name.map(str::to_owned).ok_or_else(|| BAD.into());
    };
    let numbered = |s: &str| {
        let lower = s.to_lowercase();
        ["chapter", "chương", "chap"].iter().any(|prefix| {
            lower
                .strip_prefix(prefix)
                .is_some_and(|r| r.trim().starts_with(|c: char| c.is_ascii_digit()))
        })
    };
    let prefix = if numbered(num) {
        num.to_owned()
    } else {
        format!("Chương {num}")
    };
    Ok(match name {
        Some(s) if numbered(s) => s.to_owned(),
        Some(s) => format!("{prefix}: {s}"),
        None => prefix,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let id = manga(path)?;
    let data = xhr_json(&format!(
        "{SITE}/api/v1/chapters/{id}?page={n}&limit=50&sort=desc"
    ))?;
    let rows = array(&data["data"])?;
    if rows.len() > 50 {
        return Err(LIMIT.into());
    }
    let mut entries = vec![];
    for row in rows {
        if row.get("mangaId").is_some_and(|value| value != id) {
            return Err(DENIED.into());
        }
        if row.get("locked").is_some_and(|v| v != false) {
            continue;
        }
        let number = row["chapterNumber"]
            .as_str()
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|n| n.is_finite());
        let order = row["order"]
            .as_f64()
            .or(number.map(f64::from))
            .unwrap_or(f64::NEG_INFINITY);
        let item = chapter(path, part_id(required(&row["id"])?)?, &label(row)?, number)?;
        let date = row["publishedAt"]
            .as_str()
            .or_else(|| row["createdAt"].as_str())
            .unwrap_or_default();
        entries.push((order, item, date.to_owned()));
    }
    entries.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut chapters, dates): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .map(|(_, item, date)| (item, date))
        .unzip();
    upload_dates(&mut chapters, &dates);
    let count = data["totalPages"]
        .as_u64()
        .or_else(|| data["lastPage"].as_u64())
        .unwrap_or(1);
    Ok(ChapterPage {
        chapters,
        has_next_page: count > u64::from(n),
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let page = document(&format!("{SITE}/{path}/{}", part_id(id)?))?;
    let mut urls = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for img in page.select("img[src], img[srcset]")? {
        let raw = img.attr("src").unwrap_or_default();
        let src = raw.trim();
        if src.contains("/api/img")
            || src.starts_with("chapters/")
            || img.attr("srcset").is_some_and(|s| {
                s.contains("/api/img") || s.contains("/chapters/") && !src.contains("/chapters/")
            })
        {
            return Err(UNSUPPORTED.into());
        }
        if !src.contains("/chapters/") {
            continue;
        }
        // A root-relative document image belongs to the document's origin.
        let url = image(SITE, src)?;
        let host = origin(&url)?;
        if ![CDN, SITE].contains(&host) || !url[host.len()..].starts_with("/chapters/") {
            return Err(DENIED.into());
        }
        if seen.insert(url.clone()) {
            urls.push(url)
        }
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
