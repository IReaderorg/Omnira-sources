use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "เรียงตาม",
    options: &[
        ("อัปเดตล่าสุด", "updatedAt"),
        ("วันที่สร้าง", "createdAt"),
        ("ชื่อเรื่อง", "title"),
        ("ยอดเข้าชม", "views"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "สถานะ",
    options: &[
        ("ทั้งหมด", ""),
        ("กำลังเผยแพร่", "Ongoing"),
        ("จบแล้ว", "Completed"),
        ("หยุดพักชั่วคราว", "Hiatus"),
        ("ยกเลิก", "Cancelled"),
        ("ทั้งหมด", ""),
        ("Manga", "Manga"),
        ("Manhwa", "Manhwa"),
        ("Manhua", "Manhua"),
        ("อัปเดตล่าสุด", "updatedAt"),
        ("วันที่สร้าง", "createdAt"),
        ("ชื่อเรื่อง", "title"),
        ("ยอดเข้าชม", "views"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "ประเภท",
    options: &[
        ("ทั้งหมด", ""),
        ("Manga", "Manga"),
        ("Manhwa", "Manhwa"),
        ("Manhua", "Manhua"),
        ("อัปเดตล่าสุด", "updatedAt"),
        ("วันที่สร้าง", "createdAt"),
        ("ชื่อเรื่อง", "title"),
        ("ยอดเข้าชม", "views"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "ลำดับ",
    options: &[("มากไปน้อย", "desc"), ("น้อยไปมาก", "asc")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        TYPE.definition(),
        ORDER.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "แนว".into(),
        },
        FilterDef::Text {
            id: "exclude_genre".into(),
            label: "ยกเว้นแนว".into(),
        },
    ]
}

use crate::svelte::Table;

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comic/")
}

fn comic_path(slug: &str) -> ResultOf<String> {
    work_path(slug, "")?;
    let path = format!("comic/{slug}/");
    validate(&path)?;
    Ok(path)
}

fn comic(table: &Table, row: &Value) -> ResultOf<BookItem> {
    book(
        &comic_path(table.string(row, "slug").ok_or(BAD)?)?,
        table.string(row, "title").ok_or(BAD)?,
        table.string(row, "coverUrl"),
    )
}

fn genres(url: &mut String, filters: &[FilterValue]) -> ResultOf<()> {
    let keys = ["genre", "exclude_genre"];
    if keys.iter().all(|id| filter_text(filters, id).is_empty()) {
        return Ok(());
    }
    let table = Table::load("search/__data.json", true)?;
    let options = table.root("filterOptions")?;
    let mut by_name = std::collections::BTreeMap::new();
    for pos in array(table.at(&options["genres"])?)? {
        let row = table.at(pos)?;
        if table.at(&row["count"])?.as_u64().ok_or(BAD)? > 0 {
            by_name.insert(
                table.string(row, "label").ok_or(BAD)?,
                table.string(row, "value").ok_or(BAD)?,
            );
        }
    }
    for key in keys {
        let mut values = vec![];
        for name in filter_text(filters, key)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            values.push(*by_name.get(name).ok_or(UNSUPPORTED)?);
        }
        url.push_str(&format!("&{key}={}", encode(&values.join(","))));
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?;
        let (kind, rest) = path.split_once('/').ok_or(DENIED)?;
        let slug = rest.split('/').next().ok_or(BAD)?;
        work_path(slug, "")?;
        let path = match kind {
            "comic" => comic_path(slug)?,
            "read" => {
                let data = Table::load(&format!("read/{slug}/__data.json"), true)?;
                comic_path(data.string(data.root("comic")?, "slug").ok_or(BAD)?)?
            }
            _ => return Err(DENIED.into()),
        };
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("search/__data.json?page={n}");
    if mode == "popular" {
        url.push_str("&sort=views");
    } else if mode == "search" {
        let sort = SORT.selected(filters)?.unwrap_or("updatedAt");
        let order = ORDER.selected(filters)?.unwrap_or("desc");
        let status = STATUS.selected(filters)?.unwrap_or("");
        let kind = TYPE.selected(filters)?.unwrap_or("");
        url.push_str(&format!(
            "&search={}&sort={sort}&order={order}&status={status}&type={kind}",
            encode(q)
        ));
        genres(&mut url, filters)?;
    }
    let table = Table::load(&url, true)?;
    let mut books = vec![];
    for pos in array(table.root("searchResults")?)? {
        books.push(comic(&table, table.at(pos)?)?);
    }
    let pages = table.root("pagination")?;
    Ok(BookPage {
        books,
        has_next_page: table.at(&pages["hasNext"])?.as_bool().ok_or(BAD)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let table = Table::load(&format!("{}/__data.json", path.trim_end_matches('/')), true)?;
    let row = table.root("comic")?;
    let item = comic(&table, row)?;
    if item.key != format!("{SITE}/{path}") {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    if let Ok(list) = table.at(&row["genres"])
        && !list.is_null()
    {
        for pos in array(list)? {
            genres.push(table.string(table.at(pos)?, "name").ok_or(BAD)?.into());
        }
    }
    genres.extend(table.string(row, "type").map(str::to_string));
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        genres,
        author: None,
        status: table.string(row, "status").map(str::to_string),
        description: table
            .string(row, "description")
            .filter(|s| !matches!(*s, "ยังไม่มีเรื่องย่อในตอนนี้" | "ไม่มีคำอธิบาย"))
            .map(str::to_string),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let slug = path
        .trim_end_matches('/')
        .strip_prefix("comic/")
        .ok_or(BAD)?;
    let data = xhr_json(&format!("{SITE}/api/v1/comics/{slug}/chapters"))?;
    let mut chapters = vec![];
    for row in array(&data["chapters"])? {
        let id = required(&row["slug"])?;
        work_path(id, "")?;
        let raw = required(&row["number"])?;
        let number = raw.strip_suffix(".0").unwrap_or(raw);
        let title = format!("ตอนที่ {number} {}", row["title"].as_str().unwrap_or(""));
        chapters.push(chapter(path, id, &title, number.parse().ok())?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = Table::load(&format!("read/{id}/__data.json"), true)?;
    if comic_path(data.string(data.root("comic")?, "slug").ok_or(BAD)?)? != path {
        return Err(DENIED.into());
    }
    let reader = data.root("chapter")?;
    let mut urls = vec![];
    for pos in array(data.at(&reader["images"])?)? {
        urls.push(image(SITE, required(data.at(pos)?)?)?);
    }
    Ok(Images::Direct(urls))
}
