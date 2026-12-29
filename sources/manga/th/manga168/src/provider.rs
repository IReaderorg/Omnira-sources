use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[("Latest updates", "latest"), ("Most popular", "popular")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("On hiatus", "hiatus"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("Action ต่อสู้", "Action ต่อสู้"),
        ("Adult ผู้ใหญ่", "Adult ผู้ใหญ่"),
        ("Adventure ผจญภัย", "Adventure ผจญภัย"),
        ("Comedy ตลก", "Comedy ตลก"),
        ("Doujin โดจิน", "Doujin โดจิน"),
        ("Drama ดราม่า", "Drama ดราม่า"),
        ("Ecchi ลามก", "Ecchi ลามก"),
        ("Fantasy แฟนตาซี", "Fantasy แฟนตาซี"),
        ("Gender Bender", "Gender Bender"),
        ("Harem", "Harem"),
        ("Hentai", "Hentai"),
        ("Historical ย้อนยุค", "Historical ย้อนยุค"),
        ("Horror สยองขวัญ", "Horror สยองขวัญ"),
        ("Isekai ต่างโลก", "Isekai ต่างโลก"),
        ("Josei โจเซย์", "Josei โจเซย์"),
        ("Manhua มังฮัว", "Manhua มังฮัว"),
        ("Manhwa มังฮวา", "Manhwa มังฮวา"),
        ("Martial Arts จอมยุทธ์", "Martial Arts จอมยุทธ์"),
        ("Mature ผู้ใหญ่", "Mature ผู้ใหญ่"),
        ("Mystery ลึกลับ", "Mystery ลึกลับ"),
        ("Psychological จิตวิทยา", "Psychological จิตวิทยา"),
        ("Romance โรแมนซ์", "Romance โรแมนซ์"),
        ("School Life ชีวิตประจำวัน", "School Life ชีวิตประจำวัน"),
        ("Sci-fi ไซ-ไฟ", "Sci-fi ไซ-ไฟ"),
        ("Seinen เซ็นเน็น", "Seinen เซ็นเน็น"),
        ("Shoujo โชโจ", "Shoujo โชโจ"),
        ("Shoujo Ai", "Shoujo Ai"),
        ("Shounen โชเน็น", "Shounen โชเน็น"),
        ("Shounen Ai", "Shounen Ai"),
        ("Slice of Life ชีวิตประจำวัน", "Slice of Life ชีวิตประจำวัน"),
        ("Smut", "Smut"),
        ("Sports", "Sports"),
        ("Supernatural เหนือธรรมชาติ", "Supernatural เหนือธรรมชาติ"),
        ("Tragedy โศกนาฏกรรม", "Tragedy โศกนาฏกรรม"),
        ("Yaoi", "Yaoi"),
        ("Yuri", "Yuri"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), STATUS.definition(), GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn views(item: &Value) -> u64 {
    item["views"]
        .as_u64()
        .or_else(|| item["views"].as_str()?.parse().ok())
        .unwrap_or(0)
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let path = format!("manga/{}", required(&row["slug"])?);
    validate(&path)?;
    book(&path, required(&row["title"])?, row["coverImage"].as_str())
}

fn series(path: &str) -> ResultOf<Value> {
    let doc = document(&format!("{SITE}/{path}"))?;
    crate::next::props(&doc, |v| v["series"].is_array())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if mode != "search" {
        if mode == "popular" && n > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let url = if mode == "popular" {
            format!("{SITE}/api/manga/daily-popular?period=weekly")
        } else {
            format!("{SITE}/api/manga/mangas?page={n}")
        };
        let result = xhr_json(&url)?;
        let pages = result["pagecount"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or(n);
        let books = array(&result["data"])?
            .iter()
            .map(card)
            .collect::<ResultOf<Vec<_>>>()?;
        return Ok(BookPage {
            books,
            has_next_page: mode == "latest" && n < pages,
        });
    }
    let data = series("manga")?;
    let mut items = vec![];
    let query = q.to_lowercase();
    let slug = query.replace(' ', "-");
    let genre = GENRE.selected(filters)?.unwrap_or("");
    let state = STATUS.selected(filters)?.unwrap_or("");
    for item in array(&data["series"])? {
        let status = item["status"].as_str().unwrap_or("").to_lowercase();
        if !state.is_empty() && state != status && !(state == "hiatus" && status == "dropped") {
            continue;
        }
        if !genre.is_empty()
            && !item["genres"]
                .as_array()
                .is_some_and(|tags| tags.iter().any(|v| v == genre))
        {
            continue;
        }
        if required(&item["title"])?.to_lowercase().contains(&query)
            || required(&item["slug"])?.to_lowercase().contains(&slug)
        {
            items.push(item);
        }
    }
    if SORT.selected(filters)? == Some("popular") {
        items.sort_by_key(|v| std::cmp::Reverse(views(v)));
    } else {
        items.sort_by(|a, b| b["updatedAt"].as_str().cmp(&a["updatedAt"].as_str()));
    }
    let start = (n - 1) as usize * 20;
    let more = start + 20 < items.len();
    let books = items
        .into_iter()
        .skip(start)
        .take(20)
        .map(card)
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn work(path: &str) -> ResultOf<Value> {
    let data = series(path)?;
    let slug = path.strip_prefix("manga/").ok_or(BAD)?;
    array(&data["series"])?
        .iter()
        .find(|v| v["slug"] == slug)
        .cloned()
        .ok_or_else(|| BAD.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = work(path)?;
    let item = card(&row)?;
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: row["author"].as_str().map(str::to_string),
        description: row["description"].as_str().map(str::to_string),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .collect(),
        status: row["status"].as_str().map(str::to_string),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let row = work(path)?;
    let mut items = vec![];
    for part in array(&row["chapters"])? {
        let Some(id) = part["id"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(number) = part["number"].as_f64() else {
            continue;
        };
        work_path(id, "")?;
        let fallback = format!("Chapter {number}");
        let title = part["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&fallback);
        items.push((number, chapter(path, id, title, Some(number as f32))?));
    }
    items.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(ChapterPage {
        chapters: items.into_iter().map(|(_, c)| c).collect(),
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = work(path)?;
    let manga = required(&data["id"])?;
    work_path(manga, "")?;
    let part = array(&data["chapters"])?
        .iter()
        .find(|v| v["id"] == id)
        .ok_or(DENIED)?;
    let number = part["number"].as_f64().ok_or(BAD)?;
    let response = xhr_json(&format!(
        "{SITE}/api/manga/mangas/{manga}/{number}/images?v=2"
    ))?;
    if !response["data"].is_array() && !response["p"].is_null() {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for page in array(&response["data"])? {
        let src = page.as_str().ok_or(BAD)?.trim();
        if !src.is_empty() {
            urls.push(image(SITE, src)?);
        }
    }
    Ok(Images::Direct(urls))
}
