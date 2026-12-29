use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const TYPE: Select<'static> = Select {
    id: "type",
    label: "ประเภท",
    options: &[
        ("ทุกประเภท", ""),
        ("มังงะ", "manga"),
        ("มันฮัว", "manhua"),
        ("มันฮวา", "manhwa"),
        ("โดจิน", "doujin"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "สถานะ",
    options: &[
        ("ทั้งหมด", ""),
        ("ยังไม่จบ", "ongoing"),
        ("จบแล้ว", "complete"),
        ("พักชั่วคราว", "hiatus"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "เรียงตาม",
    options: &[
        ("ยอดนิยม", "popular"),
        ("อัปเดตล่าสุด", "updated"),
        ("คะแนนสูงสุด", "rating"),
        ("บุ๊กมาร์กมากสุด", "bookmarked"),
        ("ชื่อเรื่อง ก-ฮ", "title"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        TYPE.definition(),
        STATUS.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "tags".into(),
            label: "แนว".into(),
        },
    ]
}

fn illustrated(value: &str) -> bool {
    matches!(value, "manga" | "manhwa" | "manhua" | "doujin")
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (kind, slug) = path.split_once('/').ok_or(DENIED)?;
    if !illustrated(kind) {
        return Err(DENIED.into());
    }
    work_path(slug, "")
}

fn series_path(row: &Value) -> ResultOf<String> {
    let path = format!(
        "{}/{}",
        required(&row["contentType"])?,
        required(&row["slug"])?
    );
    validate(&path)?;
    Ok(path)
}

fn chapter_data(id: &str) -> ResultOf<Value> {
    work_path(id, "")?;
    chapter_json(
        &format!("{SITE}/api/chapters/{id}"),
        &format!("{SITE}/chapter/{id}"),
    )
}

fn score(row: &Value) -> f64 {
    if row["ratingCount"].as_u64().unwrap_or(0) == 0 {
        -1.0
    } else {
        row["ratingAverage"].as_f64().unwrap_or(0.0)
    }
}

fn updated(row: &Value) -> &str {
    row["latestPublishedAt"]
        .as_str()
        .or(row["updatedAt"].as_str())
        .unwrap_or("")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut kind = TYPE.selected(filters)?.unwrap_or("");
    let mut query = q;
    if let Some(link) = [SITE, "https://www.manga-th.net"]
        .iter()
        .find_map(|host| q.strip_prefix(*host)?.strip_prefix('/'))
    {
        let (raw, args) = link.split_once('?').unwrap_or((link, ""));
        let mut parts = raw.trim_end_matches('/').split('/');
        let segment = parts.next().ok_or(DENIED)?;
        let id = parts.next().unwrap_or("");
        if segment == "library" {
            kind = if illustrated(id) { id } else { "" };
            query = args
                .split('&')
                .find_map(|s| s.strip_prefix("q="))
                .unwrap_or("");
            if query.contains(['%', '+']) {
                return Err(UNSUPPORTED.into());
            }
        } else {
            let path = if segment == "chapter" {
                series_path(&chapter_data(id)?["content"])?
            } else {
                format!("{segment}/{id}")
            };
            validate(&path)?;
            return Ok(one_book(details(&path)?));
        }
    }
    let route = if kind.is_empty() {
        "library".to_owned()
    } else {
        format!("library/{kind}")
    };
    let rows = component_data(&format!("{SITE}/{route}"))?;
    let catalog = crate::next::flight(&rows, |v| {
        v.as_array().is_some_and(|items| {
            items
                .first()
                .is_some_and(|row| row["contentType"].is_string() && row["slug"].is_string())
        })
    })?;
    let terms = query.to_lowercase();
    let status = STATUS.selected(filters)?.unwrap_or("");
    let tags: Vec<_> = filter_text(filters, "tags")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect();
    let mut entries = vec![];
    for row in array(&catalog)? {
        let category = required(&row["contentType"])?;
        if !illustrated(category)
            || (!kind.is_empty() && kind != category)
            || !required(&row["searchText"])?.contains(&terms)
            || (!status.is_empty() && row["status"] != status)
        {
            continue;
        }
        let available = array(&row["tags"])?;
        if tags.iter().all(|tag| {
            available
                .iter()
                .any(|t| t.as_str().is_some_and(|s| s.to_lowercase() == *tag))
        }) {
            entries.push(row);
        }
    }
    let sort = if mode == "latest" {
        "updated"
    } else {
        SORT.selected(filters)?.unwrap_or("popular")
    };
    entries.sort_by(|a, b| match sort {
        "updated" => updated(b).cmp(updated(a)),
        "rating" => score(b).total_cmp(&score(a)),
        "bookmarked" => b["bookmarkCount"]
            .as_u64()
            .cmp(&a["bookmarkCount"].as_u64()),
        "title" => a["title"].as_str().cmp(&b["title"].as_str()),
        _ => b["totalViews"].as_u64().cmp(&a["totalViews"].as_u64()),
    });
    let start = (n as usize - 1) * 64;
    let more = entries.len() > start + 64;
    let mut books = vec![];
    for row in entries.into_iter().skip(start).take(64) {
        let src = row["coverUrl"].as_str().map(|s| {
            format!(
                "{}{}",
                crate::ORIGINS[1],
                s.strip_prefix("/api/assets").unwrap_or(s)
            )
        });
        books.push(book(
            &series_path(row)?,
            required(&row["title"])?,
            src.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn series(doc: &Node) -> ResultOf<Value> {
    crate::next::props(doc, |v| v["chapters"].is_array() && v["tags"].is_array())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let graph = linked_data(&doc)?;
    let row = array(&graph["@graph"])?
        .iter()
        .find(|v| v["@type"] == "ComicSeries")
        .ok_or(BAD)?;
    let data = series(&doc)?;
    let mut genres = vec![path.split('/').next().ok_or(BAD)?.to_owned()];
    for tag in array(&data["tags"])? {
        let name = required(tag)?;
        if !genres.iter().any(|s| s.eq_ignore_ascii_case(name)) {
            genres.push(name.into());
        }
    }
    let src = row["image"].as_str().map(|s| {
        if let Some((base, tail)) = s.split_once("/_img/v2/")
            && let Some((_, file)) = tail.split_once('/')
            && let Some(name) = file.strip_suffix(".jpg")
        {
            return format!("{base}/{name}");
        }
        s.to_owned()
    });
    Ok(BookDetails {
        key,
        title: required(&row["name"])?.into(),
        genres,
        cover_url: cover(src.as_deref()),
        author: row["author"]["name"].as_str().map(str::to_string),
        description: data["synopsis"].as_str().map(str::to_string),
        status: row["creativeWorkStatus"].as_str().map(str::to_string),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = series(&document(&format!("{SITE}/{path}"))?)?;
    let prices = match data.get("coinPrices") {
        None => None,
        Some(value) => Some(value.as_object().ok_or(DENIED)?),
    };
    let mut chapters = vec![];
    for row in array(&data["chapters"])? {
        let id = required(&row["id"])?;
        work_path(id, "")?;
        if prices.is_some_and(|map| map.contains_key(id)) {
            continue;
        }
        let num = row["chapterNumber"].as_f64().ok_or(BAD)?;
        let label = format!("Chapter {num}");
        let title = row["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&label);
        chapters.push(chapter(
            path,
            &format!("chapter/{id}"),
            title,
            Some(num as f32),
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = chapter_data(id.strip_prefix("chapter/").ok_or(DENIED)?)?;
    if series_path(&data["content"])? != path {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for row in array(&data["pages"])? {
        if let Some(src) = row["translatedImageUrl"]
            .as_str()
            .or(row["imageUrl"].as_str())
        {
            urls.push(image(SITE, src)?);
        }
    }
    Ok(Images::Direct(urls))
}
