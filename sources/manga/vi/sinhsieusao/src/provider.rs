use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[("Mới nhất", ""), ("Xem nhiều nhất", "views")],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Hình thức",
    options: &[
        ("Tất cả", ""),
        ("Series", "series"),
        ("Oneshot", "oneshot"),
        ("Short Manga", "short-manga"),
        ("Album ảnh", "album-anh"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        KIND.definition(),
        FilterDef::Text {
            id: "tags".into(),
            label: "Thể loại".into(),
        },
        FilterDef::Text {
            id: "exclude_tags".into(),
            label: "Loại trừ".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("works/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/works/")) {
        let path = format!("works/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = if mode == "popular" {
        format!("{SITE}/api/v1/works/top?period=monthly")
    } else {
        let mut args = vec![];
        if !q.is_empty() {
            args.push(format!("q={}", encode(q)));
        }
        if let Some(sort) = SORT.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("sort={sort}"));
        }
        if let Some(kind) = KIND.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("tags%5B%5D={kind}"));
        }
        for name in ["tags", "exclude_tags"] {
            for tag in filter_text(filters, name)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                args.push(format!("{name}%5B%5D={}", encode(tag)));
            }
        }
        args.push(format!("items=24&page={n}"));
        format!("{SITE}/api/v1/works?{}", args.join("&"))
    };
    let data = json(&url)?;
    let mut books = vec![];
    for row in data["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["kind"] != "video")
    {
        let path = format!("works/{}", row["id"].as_u64().ok_or(BAD)?);
        books.push(book(
            &path,
            required(&row["name"])?,
            row["cover_url"].as_str(),
        )?);
    }
    let meta = &data["meta"]["pagy"];
    Ok(BookPage {
        books,
        has_next_page: mode != "popular" && meta["page"].as_u64() < meta["pages"].as_u64(),
    })
}

fn work(path: &str) -> ResultOf<Value> {
    let item = json(&format!("{SITE}/api/v1/{path}"))?;
    if path != format!("works/{}", item["id"].as_u64().ok_or(BAD)?) || item["kind"] == "video" {
        return Err(DENIED.into());
    }
    Ok(item)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = work(path)?;
    let status = if row["status"] == "completed" {
        Some("completed".into())
    } else if row["metadata"]["chapters_count"].is_number()
        || row["metadata"]["photos_count"].is_number()
    {
        Some("ongoing".into())
    } else {
        None
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        cover_url: cover(row["cover_url"].as_str()),
        author: row["author_name"].as_str().map(str::to_owned),
        status,
        description: row["description"].as_str().map(str::to_owned),
        genres: row["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["name"].as_str().map(str::to_owned))
            .collect(),
    })
}

fn album(id: u64, limit: u64, offset: usize) -> ResultOf<Value> {
    let v = json(&format!(
        "{SITE}/api/v1/albums/{id}?limit={limit}&offset={offset}&photos_sort=oldest"
    ))?;
    if v["id"].as_u64() != Some(id) {
        return Err(DENIED.into());
    }
    Ok(v)
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = work(path)?;
    let id = data["workable_id"]
        .as_u64()
        .or_else(|| data["id"].as_u64())
        .ok_or(BAD)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    if data["kind"] == "album" {
        let one = album(id, 1, 0)?;
        dates.push(
            one["updated_at"]
                .as_str()
                .or_else(|| one["created_at"].as_str())
                .unwrap_or_default()
                .to_owned(),
        );
        chapters.push(chapter(path, &format!("album-{id}"), "Oneshot", Some(1.0))?);
    } else {
        let v = json(&format!("{SITE}/api/v1/mangas/{id}"))?;
        let mut rows = v["chapters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| {
                row["processing_status"].is_null() || row["processing_status"] == "processed"
            })
            .collect::<Vec<_>>();
        rows.sort_by_key(|row| std::cmp::Reverse(row["order"].as_i64()));
        for row in rows {
            let number = required(&row["number"])?;
            let name = required(&row["name"])
                .map(str::to_owned)
                .unwrap_or_else(|_| format!("Chapter {number}"));
            dates.push(row["created_at"].as_str().unwrap_or_default().to_owned());
            chapters.push(chapter(
                path,
                &row["id"].as_u64().ok_or(BAD)?.to_string(),
                &name,
                number.parse().ok(),
            )?);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

fn append(out: &mut Vec<(i64, String)>, rows: &Value) -> ResultOf<()> {
    for row in array(rows)? {
        out.push((
            row["order"].as_i64().ok_or(BAD)?,
            image(SITE, required(&row["image_url"])?)?,
        ));
        if out.len() > 1024 {
            return Err(LIMIT.into());
        }
    }
    Ok(())
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let mut pages = vec![];
    if let Some(raw) = id.strip_prefix("album-") {
        let album_id = raw.parse::<u64>().map_err(|_| BAD)?;
        let first = album(album_id, 100, 0)?;
        append(&mut pages, &first["photos"])?;
        let total = first["meta"]["photos"]["total"]
            .as_u64()
            .unwrap_or(pages.len() as u64);
        if total > 800 {
            return Err(LIMIT.into());
        }
        for _ in 1..8 {
            if pages.len() as u64 >= total {
                break;
            }
            let offset = pages.len();
            let page = album(album_id, 100, offset)?;
            append(&mut pages, &page["photos"])?;
            if pages.len() == offset {
                return Err(BAD.into());
            }
        }
        if pages.len() as u64 != total {
            return Err(BAD.into());
        }
    } else {
        let v = json(&format!("{SITE}/api/v1/chapters/{id}"))?;
        append(&mut pages, &v["pages"])?;
    }
    pages.sort_by_key(|(n, _)| *n);
    Ok(Images::Direct(
        pages.into_iter().map(|(_, url)| url).collect(),
    ))
}
