use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Mới cập nhật", ""),
        ("Lượt xem", "views"),
        ("Mới thêm", "new"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Trạng thái",
    options: &[
        ("Tất cả", ""),
        ("Đang ra", "updating"),
        ("Hoàn thành", "completed"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Thể loại".into(),
        },
    ]
}

const API: &str = "https://api.truyenkira.net";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comics/")
}

fn cover_src(row: &Value) -> Option<&str> {
    row["thumbnail"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| row["banner_image_url"].as_str())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q
        .strip_prefix(&format!("{SITE}/comics/"))
        .or_else(|| q.strip_prefix(&format!("{SITE}/chapters/")))
    {
        let path = format!("comics/{}", link.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = if !q.trim().is_empty() {
        format!("{API}/search?q={}&page={n}", encode(q))
    } else {
        let value = filter_text(filters, "genre");
        let genre = if value.is_empty() { "all" } else { value };
        work_path(genre, "")?;
        let mut url = format!("{API}/genres/{genre}?type={}&page={n}", encode(genre));
        if mode == "popular" {
            url.push_str("&sort=views");
        } else if mode != "latest" {
            for opt in [SORT, STATUS] {
                if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                    url.push_str(&format!("&{}={value}", opt.id));
                }
            }
        }
        url
    };
    let v = xhr_json(&url)?;
    let mut books = vec![];
    for row in array(&v["comics"])? {
        if row["type"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("novel"))
        {
            continue;
        }
        let Ok(id) = required(&row["id"]) else {
            continue;
        };
        let path = format!("comics/{id}");
        validate(&path)?;
        books.push(book(&path, required(&row["title"])?, cover_src(row))?);
    }
    Ok(BookPage {
        books,
        has_next_page: v["current_page"].as_u64().unwrap_or(1)
            < v["total_pages"].as_u64().unwrap_or(1),
    })
}

fn comic(path: &str) -> ResultOf<Value> {
    let row = xhr_json(&format!("{API}/{path}"))?;
    let parent = path.strip_prefix("comics/").ok_or(DENIED)?;
    if row.get("id").is_some_and(|v| v != parent)
        || row["type"]
            .as_str()
            .is_some_and(|v| v.eq_ignore_ascii_case("novel"))
    {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let v = comic(path)?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&v["title"])?.into(),
        cover_url: cover(cover_src(&v)),
        status: v["status"].as_str().map(str::to_owned),
        author: v["authors"].as_str().map(str::to_owned),
        description: v["description"].as_str().map(str::to_owned),
        genres: v["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| g["name"].as_str().map(str::to_owned))
            .collect(),
    })
}

fn free(row: &Value) -> bool {
    row["coinPrice"].is_null() || row["coinPrice"] == 0
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let data = comic(path)?;
    let mut dates = vec![];
    let mut chapters = vec![];
    for row in array(&data["chapters"])?.iter().filter(|v| free(v)) {
        if let Some(id) = row["id"].as_u64()
            && let Ok(name) = required(&row["name"])
        {
            dates.push(row["unlockAt"].as_str().unwrap_or_default().to_owned());
            chapters.push(chapter(path, &id.to_string(), name, None)?);
        }
    }
    upload_dates(&mut chapters, &dates);
    let publication = Publication {
        title: data["title"].as_str().map(str::to_owned),
        ..Publication::default()
    };
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!("{API}/{path}/chapters/{id}"))?;
    if !free(&data)
        || data
            .get("id")
            .is_some_and(|v| v.as_u64().is_none_or(|n| n.to_string() != id))
    {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for row in array(&data["images"])? {
        urls.push(image(SITE, required(&row["src"])?)?);
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
