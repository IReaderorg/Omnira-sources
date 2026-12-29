use crate::{SITE, reader::*};

const API: &str = "https://asw.koronaxscan.my.id";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "detail/")
}

fn available(v: &Value) -> bool {
    v["project"] == true && (v["available"].is_null() || v["available"] == "all")
}

fn rating(v: &Value) -> f32 {
    v["rating"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or_default()
}

fn latest(v: &Value) -> Option<&str> {
    v["chapters"]
        .as_array()?
        .iter()
        .filter_map(|r| r["createdAt"].as_str())
        .max()
}

fn poster(v: &Value) -> ResultOf<Option<String>> {
    v["cover_image_url"]
        .as_str()
        .map(|s| image(API, s))
        .transpose()
}

pub fn catalog(mode: &str, q: &str, _: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = ["detail", "episode", "reader"]
        .iter()
        .find_map(|prefix| q.strip_prefix(&format!("{SITE}/{prefix}/")))
    {
        let path = format!("detail/{}", raw.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let v = xhr_json(&format!("{API}/api/mangas"))?;
    let query = q.to_lowercase();
    let mut rows = array(&v["data"])?
        .iter()
        .filter(|r| {
            available(r)
                && ["title", "title_alt"].iter().any(|k| {
                    r[*k]
                        .as_str()
                        .is_some_and(|s| s.to_lowercase().contains(&query))
                })
        })
        .collect::<Vec<_>>();
    match mode {
        "popular" => rows.sort_by(|a, b| rating(b).total_cmp(&rating(a))),
        "latest" => rows.sort_by(|a, b| latest(b).cmp(&latest(a))),
        _ => {}
    }
    let mut books = vec![];
    for row in rows {
        let path = format!("detail/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            poster(row)?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn detail(path: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("detail/").ok_or(DENIED)?;
    let mut v = xhr_json(&format!("{API}/api/mangas/{slug}"))?;
    let row = v["data"].take();
    if row["slug"] != slug || !available(&row) {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = detail(path)?;
    let people: Vec<_> = ["author", "artist"]
        .iter()
        .filter_map(|k| row[*k].as_str())
        .filter(|s| !s.trim().is_empty())
        .collect();
    let genres = row["type"]
        .as_str()
        .into_iter()
        .chain(
            row["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v["name"].as_str()),
        )
        .map(str::to_owned)
        .collect();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        cover_url: cover(poster(&row)?.as_deref()),
        description: row["description"].as_str().map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    crate::numbered::records(path, array(&detail(path)?["chapters"])?, "chapter_number")
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let slug = path.strip_prefix("detail/").ok_or(DENIED)?;
    let v = xhr_json(&format!("{API}/api/mangas/{slug}/chapter/{id}"))?;
    let urls = array(&v["pages"])?
        .iter()
        .map(|r| image(API, required(&r["image_url"])?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
