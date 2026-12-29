use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "หมวดหมู่",
    options: &[
        ("ทุกหมวด", ""),
        ("รักโรแมนติก", "0"),
        ("ดราม่า", "1"),
        ("ตลก,คอมเมดี้", "2"),
        ("แฟนตาซี", "3"),
        ("เกมออนไลน์", "4"),
        ("กำลังภายใน", "5"),
        ("แอคชั่น", "6"),
        ("ผจญภัย", "7"),
        ("อดีต,อนาคต", "8"),
        ("โบราณ,ย้อนยุค", "9"),
        ("ไซไฟ,วิทยาศาสตร์", "10"),
        ("ระทึกขวัญ", "11"),
        ("สืบสวน", "12"),
        ("สะท้อนชีวิต", "13"),
        ("แฟนฟิค (FanFiction)", "14"),
        ("วาย (Yaoi)", "15"),
        ("ยูริ (Yuri)", "16"),
        ("ฮาเร็ม", "17"),
        ("ต่างโลก", "18"),
        ("ชีวิตในโรงเรียน", "19"),
        ("เกิดใหม่", "20"),
        ("ระบบ", "21"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "เรียงตาม",
    options: &[
        ("ผู้เข้าชมสูงสุด", "popular"),
        ("อัปเดตล่าสุด", "update"),
        ("ทุกหมวด", ""),
        ("ทั้งหมด", ""),
        ("จบแล้ว", "ended"),
        ("ยังไม่จบ", "continue"),
        ("ทั้งหมด", ""),
        ("ทั่วไป (PG)", "PG"),
        ("18+ ขึ้นไป (NC)", "NC"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "สถานะ",
    options: &[
        ("ทั้งหมด", ""),
        ("จบแล้ว", "ended"),
        ("ยังไม่จบ", "continue"),
        ("ทั้งหมด", ""),
        ("ทั่วไป (PG)", "PG"),
        ("18+ ขึ้นไป (NC)", "NC"),
    ],
};
const RATING: Select<'static> = Select {
    id: "rating",
    label: "เรตติ้ง",
    options: &[("ทั้งหมด", ""), ("ทั่วไป (PG)", "PG"), ("18+ ขึ้นไป (NC)", "NC")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        CATEGORY.definition(),
        SORT.definition(),
        STATUS.definition(),
        RATING.definition(),
    ]
}

const API: &str = "https://api.readrealm.co/reader/book";
const CDN: &str = "https://image.readrealm.co";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comic/")
}

fn media(file: &Value) -> ResultOf<String> {
    let name = required(&file["fileName"])?;
    let url = format!("{CDN}/{name}");
    if origin(&url)? != CDN || name.contains(':') {
        return Err(DENIED.into());
    }
    Ok(url)
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let path = format!("comic/{}", required(&row["book_ID"])?);
    validate(&path)?;
    let thumb = if row["book_cover"].is_object() {
        Some(media(&row["book_cover"])?)
    } else {
        None
    };
    let mut item = book(&path, required(&row["book_subject"])?, thumb.as_deref())?;
    item.author = row["book_writer"]["profile_name"]
        .as_str()
        .map(str::to_owned);
    Ok(item)
}

fn chapter_data(id: &str) -> ResultOf<Value> {
    work_path(id, "")?;
    let doc = document(&format!("{SITE}/comic/chapter/{id}"))?;
    crate::next::props(&doc, |v| {
        v["content_details"]["book_ID"].is_string() && v.get("chapter_content").is_some()
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?;
        let path = if let Some(id) = path.strip_prefix("comic/chapter/") {
            let data = chapter_data(id)?;
            format!("comic/{}", required(&data["content_details"]["book_ID"])?)
        } else {
            path
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let sort = if mode == "latest" {
        "update"
    } else {
        SORT.selected(filters)?.unwrap_or("popular")
    };
    let category = CATEGORY.selected(filters)?.unwrap_or("");
    let rating = RATING.selected(filters)?.unwrap_or("");
    let status = STATUS.selected(filters)?.unwrap_or("");
    let url = format!(
        "{API}/getSearchBook?searchText={}&searchType=comic&searchCategory={category}&searchStatus={status}&searchRating={rating}&searchComicType=&searchSort={sort}&page={n}",
        encode(q)
    );
    let rows = xhr_json(&url)?;
    let books = array(&rows)?
        .iter()
        .map(card)
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(BookPage {
        has_next_page: books.len() == 20,
        books,
    })
}

fn fetch_book(path: &str) -> ResultOf<Value> {
    let id = path.strip_prefix("comic/").ok_or(DENIED)?;
    let row = xhr_json(&format!(
        "{API}/getBookHomePage?book_type=comic&book_id={id}"
    ))?;
    if row["book_ID"] != id {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = fetch_book(path)?;
    let item = card(&row)?;
    let mut genres = vec![];
    for key in ["category_main", "category_secondary"] {
        if let Some(value) = row["book_category"][key].as_str().filter(|s| !s.is_empty())
            && let Some((name, _)) = CATEGORY.options.iter().find(|(_, code)| *code == value)
        {
            genres.push((*name).to_string());
        }
    }
    for key in ["book_tag", "book_tags"] {
        if let Some(tags) = row[key].as_array() {
            for tag in tags.iter().filter_map(Value::as_str) {
                let name = tag.trim_start_matches('#');
                if !genres.iter().any(|s| s == name) {
                    genres.push(name.into());
                }
            }
        }
    }
    let details = row["book_details"]
        .as_str()
        .map(Node::parse)
        .transpose()?
        .map(|doc| doc.text());
    let mut description = vec![];
    if let Some(text) = row["book_rating"].as_str() {
        description.push(text.to_string());
    }
    if let Some(text) = row["book_synopsis"].as_str()
        && !details.as_ref().is_some_and(|s| s.contains(text.trim()))
    {
        description.push(text.to_string());
    }
    description.extend(details);
    let status = if row["book_status"].as_bool().ok_or(BAD)? {
        "จบแล้ว"
    } else {
        "ยังไม่จบ"
    };
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        author: item.author,
        cover_url: item.cover_url,
        genres,
        status: Some(status.into()),
        description: (!description.is_empty()).then(|| description.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let book = fetch_book(path)?;
    let count = book["book_chapter_count"].as_u64().ok_or(BAD)?;
    let id = required(&book["book_ID"])?;
    let end = count.div_ceil(50).saturating_sub(u64::from(n - 1) * 3);
    let start = end.saturating_sub(3);
    let mut chapters = vec![];
    for index in (start..end).rev() {
        let url = format!(
            "{API}/getListChaptersSectionPage?book_type=comic&book_id={id}&start_index={}&sort=desc",
            index * 50 + 1
        );
        let data = xhr_json(&url)?;
        for row in array(&data["data"])? {
            if required(&row["book_chapter_price"])?.parse::<f64>().ok() != Some(0.0) {
                continue;
            }
            let slug = required(&row["book_chapter_ID"])?;
            work_path(slug, "")?;
            chapters.push(chapter(
                path,
                slug,
                required(&row["book_chapter_title"])?,
                None,
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: start > 0,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = chapter_data(id)?;
    if data["content_details"]["book_ID"] != path.strip_prefix("comic/").ok_or(DENIED)?
        || data["chapter_content"].is_null()
    {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(
        array(&data["chapter_content"])?
            .iter()
            .map(media)
            .collect::<ResultOf<Vec<_>>>()?,
    ))
}
