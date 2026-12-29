//! Keiyoushi Indonesian chapter-number APIs. Keep decimal numbers as part keys.
use crate::{SITE, reader::*};

pub fn records(path: &str, rows: &[Value], field: &str) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    for row in rows {
        if row.get("isPremium").is_some_and(|flag| flag != false) {
            continue;
        }
        let number = row[field].as_f64().filter(|v| v.is_finite()).ok_or(BAD)?;
        let id = number.to_string();
        let title = row["title"]
            .as_str()
            .and_then(|s| {
                let start = s.to_ascii_lowercase().rfind("chapter")?;
                let tail = s.get(start + 7..)?;
                tail.trim_start()
                    .starts_with(|c: char| c.is_ascii_digit())
                    .then(|| format!("Chapter{tail}"))
            })
            .unwrap_or_else(|| format!("Chapter {id}"));
        chapters.push(chapter(path, &id, &title, Some(number as f32))?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn ordered(rows: &Value, key: &str) -> ResultOf<Images> {
    let mut urls = vec![];
    for row in array(rows)? {
        urls.push((
            row["pageNumber"].as_u64().ok_or(BAD)?,
            image(SITE, required(&row[key])?)?,
        ));
    }
    urls.sort_by_key(|row| row.0);
    Ok(Images::Direct(
        urls.into_iter().map(|(_, url)| url).collect(),
    ))
}

pub fn response(mut result: Value) -> ResultOf<Value> {
    if result["success"] != true || result["data"].is_null() {
        return Err(BAD.into());
    }
    Ok(result["data"].take())
}

pub fn genres(options: &Value, terms: &str, key: &str) -> ResultOf<Vec<String>> {
    let mut ids = vec![];
    for item in terms.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let option = array(options)?
            .iter()
            .find(|r| r["name"] == item || r[key] == item)
            .ok_or(UNSUPPORTED)?;
        ids.push(required(&option[key])?.to_string());
    }
    Ok(ids)
}
