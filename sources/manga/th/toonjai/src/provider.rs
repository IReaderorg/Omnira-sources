use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select { id: "category", label: "หมวดหมู่", options: &[
    ("ทั้งหมด", ""),
    ("ต่อสู้", "action"),
    ("ผู้ใหญ่", "adult"),
    ("ผจญภัย", "adventure"),
    ("ตลก", "comedy"),
    ("โดจิน", "doujin"),
    ("ดราม่า", "drama"),
    ("ลามก", "ecchi"),
    ("แฟนตาซี", "fantasy"),
    ("ต่างโลก", "isekai"),
    ("มังงะญี่ปุ่น", "manga"),
    ("มังงะจีน", "manhua"),
    ("มังงะเกาหลี", "manhwa"),
    ("มังงะแนะนำ", "recommends"),
    ("โรแมนติก", "romance"),
    ("ไซไฟ", "sci-fi"),
    ("เกิดใหม่", "tensei"),
    ("มังงะวาย", "yaoi"),
] };

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition()]
}

use crate::{episodes, next::flight};

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "content/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut category = CATEGORY.selected(filters)?.unwrap_or("");
    let mut query = q;
    if let Some(raw) = episodes::linked(q) {
        let (route, args) = raw.split_once('?').unwrap_or((raw, ""));
        if let Some(slug) = route.strip_prefix("content/") {
            let path = format!("content/{}", slug.split('/').next().ok_or(BAD)?);
            validate(&path)?;
            return Ok(one_book(details(&path)?));
        }
        category = route.strip_prefix("categories/").ok_or(DENIED)?.trim_end_matches('/');
        work_path(category, "")?;
        query = episodes::query(args, "q").unwrap_or("");
        if query.contains(['%', '+']) { return Err(UNSUPPORTED.into()); }
    }
    let path = match mode {
        "popular" => "popular".to_owned(),
        "latest" => "latest".to_owned(),
        _ if !category.is_empty() => format!("categories/{category}"),
        _ => "latest".to_owned(),
    };
    let mut url = format!("{SITE}/{path}?");
    if !query.is_empty() { url.push_str(&format!("q={}&", encode(query))); }
    if n > 1 { url.push_str(&format!("page={n}&")); }
    url.push_str("_rsc=");
    let data = component_data(&url)?;
    let mut books = vec![];
    match flight(&data, |v| v["items"].is_array()) {
        Ok(result) => {
            for row in array(&result["items"])? {
                let path = format!("content/{}", required(&row["slug"])?);
                validate(&path)?;
                books.push(book(&path, required(&row["name"])?, row["thumbnailImage"].as_str())?);
            }
        }
        Err(_) if !query.is_empty() && flight(&data, Value::is_object).is_ok() => {}
        Err(error) => return Err(error),
    }
    let more = flight(&data, |v| v["aria-label"] == "หน้าถัดไป" && v["href"].is_string()).is_ok();
    Ok(BookPage { books, has_next_page: more })
}

fn series(path: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("content/").ok_or(DENIED)?;
    let data = component_data(&format!("{SITE}/{path}?_rsc="))?;
    flight(&data, |v| v["slug"] == slug && v["episodes"].is_array())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let mut genres = vec![];
    if let Some(tags) = row["genres"].as_array() {
        for tag in tags {
            let name = required(&tag["name"])?;
            genres.push(name.split_once(" - ").map_or(name, |(_, value)| value).into());
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"), title: required(&row["name"])?.into(), author: None,
        status: row["completionStatus"].as_str().map(str::to_string), cover_url: cover(row["thumbnailImage"].as_str()),
        description: row["description"].as_str().map(Node::parse).transpose()?.map(|doc| doc.text()), genres,
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let row = series(path)?;
    if matches!(row["ageRating"].as_str(), Some("R" | "NC")) { return Err(DENIED.into()); }
    episodes::index(path, &row["episodes"], false)
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let text = component_data(&format!("{SITE}/{path}/episode/{id}?_rsc="))?;
    let data = flight(&text, |v| v.get("isRestricted").is_some() && v["images"].is_array())?;
    if data["isRestricted"] != false { return Err(DENIED.into()); }
    let mut urls = vec![];
    for value in array(&data["images"])? {
        urls.push(image(SITE, required(value)?)?);
    }
    Ok(Images::Direct(urls))
}
