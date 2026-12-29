use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select { id: "sort", label: "เรียงตาม", options: &[
    ("ค่าเริ่มต้น", ""),
    ("ล่าสุด", "recent"),
    ("ยอดนิยม", "popularity"),
    ("คะแนนสูง", "rating"),
    ("A-Z", "alphabetical"),
    ("ทั้งหมด", ""),
    ("Action - แอ็คชั่น", "action"),
    ("Adult - ผู้ใหญ่", "adult"),
    ("Adventure - ผจญภัย", "adventure"),
    ("Comedy - ตลก", "comedy"),
    ("Drama - ดราม่า", "drama"),
    ("Ecchi - ลามก", "ecchi"),
    ("Fantasy - แฟนตาซี", "fantasy"),
    ("Isekai - อิเซไก", "isekai"),
    ("Manga - มังงะญี่ปุ่น", "manga"),
    ("Manhua - มังงะจีน", "manhua"),
    ("Manhwa - มังงะเกาหลี", "manhwa"),
    ("Recommend - มังงะแนะนำ", "recommends"),
    ("Romance - โรแมนซ์", "romance"),
    ("Sci-Fi - ไซไฟ", "sci-fi"),
    ("Tensei - เกิดใหม่", "tensei"),
    ("Yaoi - วาย / BL", "yaoi"),
    ("ทั้งหมด", ""),
    ("กำลังอัปเดต", "ONGOING"),
    ("จบแล้ว", "COMPLETED"),
    ("ทั้งหมด", ""),
    ("ญี่ปุ่น", "jp"),
    ("เกาหลี", "kr"),
    ("จีน", "cn"),
    ("ไทย", "th"),
    ("ทั้งหมด", ""),
    ("G", "G"),
    ("PG", "PG"),
    ("R", "R"),
    ("NC-17", "NC"),
] };
const GENRE: Select<'static> = Select { id: "genre", label: "หมวดหมู่", options: &[
    ("ทั้งหมด", ""),
    ("Action - แอ็คชั่น", "action"),
    ("Adult - ผู้ใหญ่", "adult"),
    ("Adventure - ผจญภัย", "adventure"),
    ("Comedy - ตลก", "comedy"),
    ("Drama - ดราม่า", "drama"),
    ("Ecchi - ลามก", "ecchi"),
    ("Fantasy - แฟนตาซี", "fantasy"),
    ("Isekai - อิเซไก", "isekai"),
    ("Manga - มังงะญี่ปุ่น", "manga"),
    ("Manhua - มังงะจีน", "manhua"),
    ("Manhwa - มังงะเกาหลี", "manhwa"),
    ("Recommend - มังงะแนะนำ", "recommends"),
    ("Romance - โรแมนซ์", "romance"),
    ("Sci-Fi - ไซไฟ", "sci-fi"),
    ("Tensei - เกิดใหม่", "tensei"),
    ("Yaoi - วาย / BL", "yaoi"),
    ("ทั้งหมด", ""),
    ("กำลังอัปเดต", "ONGOING"),
    ("จบแล้ว", "COMPLETED"),
    ("ทั้งหมด", ""),
    ("ญี่ปุ่น", "jp"),
    ("เกาหลี", "kr"),
    ("จีน", "cn"),
    ("ไทย", "th"),
    ("ทั้งหมด", ""),
    ("G", "G"),
    ("PG", "PG"),
    ("R", "R"),
    ("NC-17", "NC"),
] };
const STATUS: Select<'static> = Select { id: "status", label: "สถานะ", options: &[
    ("ทั้งหมด", ""),
    ("กำลังอัปเดต", "ONGOING"),
    ("จบแล้ว", "COMPLETED"),
    ("ทั้งหมด", ""),
    ("ญี่ปุ่น", "jp"),
    ("เกาหลี", "kr"),
    ("จีน", "cn"),
    ("ไทย", "th"),
    ("ทั้งหมด", ""),
    ("G", "G"),
    ("PG", "PG"),
    ("R", "R"),
    ("NC-17", "NC"),
] };
const COUNTRY: Select<'static> = Select { id: "country", label: "ประเทศ", options: &[
    ("ทั้งหมด", ""),
    ("ญี่ปุ่น", "jp"),
    ("เกาหลี", "kr"),
    ("จีน", "cn"),
    ("ไทย", "th"),
    ("ทั้งหมด", ""),
    ("G", "G"),
    ("PG", "PG"),
    ("R", "R"),
    ("NC-17", "NC"),
] };
const AGE: Select<'static> = Select { id: "age", label: "เรทอายุ", options: &[
    ("ทั้งหมด", ""),
    ("G", "G"),
    ("PG", "PG"),
    ("R", "R"),
    ("NC-17", "NC"),
] };

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), GENRE.definition(), STATUS.definition(), COUNTRY.definition(), AGE.definition()]
}

use crate::episodes;
const CDN: &str = "https://storage.whytoon.com";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "content/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut query = q;
    let mut args = "";
    let mut genre = GENRE.selected(filters)?.unwrap_or("");
    if let Some(raw) = episodes::linked(q) {
        let (path, params) = raw.split_once('?').unwrap_or((raw, ""));
        let mut parts = path.split('/');
        let kind = parts.next().ok_or(BAD)?;
        let slug = parts.next().unwrap_or("");
        if kind == "content" {
            let path = format!("content/{slug}");
            validate(&path)?;
            return Ok(one_book(details(&path)?));
        }
        if kind != "browse" || params.contains(['%', '+']) { return Err(UNSUPPORTED.into()); }
        args = params;
        genre = if slug == "page" { "" } else { slug };
        query = episodes::query(args, "q").unwrap_or("");
    }
    let sort = match mode {
        "popular" => "popularity",
        "latest" => "recent",
        _ => episodes::query(args, "sort").or(SORT.selected(filters)?)
            .filter(|s| !s.is_empty()).unwrap_or(if query.is_empty() { "recent" } else { "relevance" }),
    };
    let mut fields = vec![format!("\"sort\":{}", Value::from(sort)), format!("\"page\":{n}"), "\"limit\":20".to_string()];
    for (key, value) in [
        ("q", query), ("genre", genre),
        ("completionStatus", STATUS.selected(filters)?.unwrap_or("")),
        ("countryOrigin", COUNTRY.selected(filters)?.unwrap_or("")),
        ("ageRating", AGE.selected(filters)?.unwrap_or("")),
    ] {
        let selected = episodes::query(args, key).unwrap_or(value);
        if !selected.is_empty() {
            fields.push(format!("\"{key}\":{}", Value::from(selected)));
        }
    }
    let input = format!("{{\"json\":{{{}}}}}", fields.join(","));
    let data = xhr_json(&format!("{SITE}/api/trpc/content.search?input={}", encode(&input)))?;
    let result = &data["result"]["data"]["json"];
    let mut books = vec![];
    for row in array(&result["data"])? {
        let path = format!("content/{}", required(&row["slug"])?);
        validate(&path)?;
        let src = row["thumbnailImage"].as_str().map(|s| format!("{CDN}/{s}"));
        books.push(book(&path, required(&row["name"])?, src.as_deref())?);
    }
    let pages = &result["pagination"];
    Ok(BookPage { books, has_next_page: pages["page"].as_u64().ok_or(BAD)? < pages["totalPages"].as_u64().ok_or(BAD)? })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let src = attr(&doc, "img[src*='/_ndcovers/']", "src")?.and_then(|s| {
        let path = s.split_once("/content/")?.1.split('?').next()?;
        Some(format!("{CDN}/content/{path}"))
    });
    let mut status = None;
    let mut description = None;
    for group in doc.select("*:has(> span + span)")? {
        if field(&group, "span")?.as_deref() == Some("สถานะ:") {
            status = field(&group, "span + span")?;
            break;
        }
    }
    for group in doc.select("*:has(> h2 + div)")? {
        if field(&group, "h2")?.is_some_and(|s| s.contains("เรื่องย่อ")) {
            description = field(&group, "h2 + div")?;
            break;
        }
    }
    Ok(BookDetails {
        key, title: field(&doc, "h1")?.ok_or(BAD)?, author: None, description, status, cover_url: cover(src.as_deref()),
        genres: doc.select("h1 + div a[href^='/browse/']")?.iter().map(Node::text).collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let data = crate::next::props(&doc, |v| v["contentSlug"].is_string() && v["episodes"].is_array())?;
    if required(&data["contentSlug"])? != path.strip_prefix("content/").ok_or(DENIED)? {
        return Err(DENIED.into());
    }
    episodes::index(path, &data["episodes"], true)
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}/{id}"))?;
    let data = crate::next::props(&doc, |v| v["data"]["images"].is_array() && v["slug"].is_string() && v.get("no").is_some())?;
    if data["slug"] != path.strip_prefix("content/").ok_or(DENIED)?
        || data["no"].as_f64().ok_or(BAD)?.to_string() != id { return Err(DENIED.into()); }
    let mut urls = vec![];
    for src in array(&data["data"]["images"])? {
        let url = image(CDN, required(src)?)?;
        if origin(&url)? != CDN { return Err(DENIED.into()); }
        urls.push(url);
    }
    Ok(Images::Direct(urls))
}
