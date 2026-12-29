//! Apache-2.0, Keiyoushi fr/scanr and fr/lesporoiniens at 79b9d048914d.
//! Fetch only a bounded part of the remote file index in a single call.
use crate::{MODULE, SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    clean,
    select,
    option_fields,
    string,
    scalar,
    list,
);

const SCAN: &str = "https://cdn.teamscanr.fr";
pub fn filters() -> Vec<FilterDef> {
    if MODULE == "scanr" {
        option_fields(&[("type", "Type"), ("status", "État"), ("adult", "Public")])
    } else {
        vec![]
    }
}
pub fn validate(path: &str) -> ResultOf<()> {
    clean(path).map(|_| ())
}
fn index() -> ResultOf<Vec<(String, String)>> {
    if MODULE == "scanr" {
        let data = xhr_json(&format!("{SCAN}/index.json"))?;
        return data
            .as_object()
            .ok_or(BAD)?
            .iter()
            .map(|(key, file)| Ok((key.clone(), scalar(file)?)))
            .collect();
    }
    let data = xhr_json(&format!("{SITE}/data/config.json"))?;
    array(&data["LOCAL_SERIES_FILES"])?
        .iter()
        .map(|v| Ok((String::new(), scalar(v)?)))
        .collect()
}
fn source(file: &str) -> ResultOf<Value> {
    if !file.ends_with(".json") {
        return Err(BAD.into());
    }
    for part in file.split('/') {
        clean(part)?;
    }
    let base = if MODULE == "scanr" {
        SCAN.to_owned()
    } else {
        format!("{SITE}/data/series")
    };
    xhr_json(&format!("{base}/{file}"))
}
fn title(data: &Value) -> ResultOf<String> {
    let name = scalar(&data["title"])?;
    if data["konami"] == true {
        if !crate::MATURE {
            return Err(DENIED.into());
        }
        return Ok(format!("[+18] {name}"));
    }
    Ok(name)
}
fn wanted(f: &[FilterValue], key: &str, actual: &str) -> bool {
    let value = filter_text(f, key);
    value.is_empty() || value.split(',').any(|s| s == actual || s == "all")
}
pub fn catalog(_mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let files = index()?;
    let start = (n as usize - 1).saturating_mul(6);
    let mut books = vec![];
    let search = q.trim().to_lowercase();
    for (slug, file) in files.iter().skip(start).take(6) {
        let row = source(file)?;
        let name = title(&row)?;
        let path = if MODULE == "scanr" {
            if row["slug"] != slug.as_str()
                || !name.to_lowercase().contains(&search)
                || !wanted(f, "type", if row["os"] == true { "os" } else { "series" })
                || !wanted(
                    f,
                    "status",
                    if row["os"] == true || row["completed"] == true {
                        "completed"
                    } else {
                        "ongoing"
                    },
                )
                || !wanted(
                    f,
                    "adult",
                    if row["konami"] == true {
                        "18"
                    } else {
                        "normal"
                    },
                )
            {
                continue;
            }
            slug.clone()
        } else {
            let mut keys = list(&row["alternative_titles"], "");
            keys.extend(
                ["title", "author", "artist"]
                    .into_iter()
                    .filter_map(|k| string(&row[k])),
            );
            if !keys.iter().any(|s| s.to_lowercase().contains(&search)) {
                continue;
            }
            let ascii = name
                .to_lowercase()
                .chars()
                .filter(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || c.is_whitespace() || *c == '-'
                })
                .collect::<String>();
            ascii.split_whitespace().collect::<Vec<_>>().join("-")
        };
        books.push(book(clean(&path)?, &name, row["cover"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: start.saturating_add(6) < files.len(),
    })
}
fn embedded(url: &str, selector: &str) -> ResultOf<Value> {
    let doc = page(url)?;
    let raw = need(&doc, selector)?;
    serde_json::from_str(&raw).map_err(|_| BAD.into())
}
fn series(path: &str) -> ResultOf<Value> {
    if MODULE == "scanr" {
        let (_, file) = index()?
            .into_iter()
            .find(|(slug, _)| slug == path)
            .ok_or(BAD)?;
        let data = source(&file)?;
        if data["slug"] != path {
            return Err(BAD.into());
        }
        return Ok(data);
    }
    embedded(&format!("{SITE}/{path}"), "#series-data-placeholder")
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let status = if MODULE == "scanr" {
        Some(
            if row["os"] == true || row["completed"] == true {
                "Completed"
            } else {
                "Ongoing"
            }
            .to_owned(),
        )
    } else {
        string(&row["release_status"])
    };
    let mut creators = vec![];
    for key in ["author", "artist"] {
        if let Some(v) = string(&row[key])
            && !creators.contains(&v)
        {
            creators.push(v);
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: title(&row)?,
        cover_url: cover(row["cover"].as_str()),
        author: (!creators.is_empty()).then(|| creators.join(", ")),
        status,
        genres: list(&row["tags"], ""),
        description: string(&row["description"])
            .filter(|v| !v.to_lowercase().contains("pas de synopsis")),
    })
}
fn group(row: &Value) -> ResultOf<(&str, &str)> {
    if row["licencied"] == true || row["licensed"] == true {
        return Err(DENIED.into());
    }
    let (key, value) = row["groups"]
        .as_object()
        .and_then(|g| g.iter().next())
        .ok_or(BAD)?;
    Ok((key, required(value)?))
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n > 1 {
        return Err("source.removed".into());
    }
    let data = series(path)?;
    let entries = data["chapters"].as_object().ok_or(BAD)?;
    let single = if MODULE == "scanr" {
        data["os"] == true
    } else {
        entries.len() == 1
    };
    let mut chapters = vec![];
    for (id, row) in entries {
        let Ok((team, _)) = group(row) else {
            continue;
        };
        let mut label = if single {
            "One Shot".into()
        } else {
            format!("Chapitre {id}")
        };
        if let Some(vol) = string(&row["volume"]) {
            label = format!("Vol. {vol} · {label}");
        }
        if let Some(v) = string(&row["title"]) {
            label.push_str(&format!(" – {v}"));
        }
        if !team.is_empty() {
            label.push_str(&format!(" ({team})"));
        }
        let mut part = chapter(path, clean(id)?, &label, id.parse().ok())?;
        part.date_upload = string(&row["last_updated"])
            .and_then(|s| s.parse::<i64>().ok())
            .and_then(|v| v.checked_mul(1000));
        chapters.push(part);
    }
    chapters.sort_by(|a, b| {
        a.number
            .unwrap_or_default()
            .total_cmp(&b.number.unwrap_or_default())
    });
    if chapters.is_empty() {
        return Err(DENIED.into());
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    clean(id)?;
    let data = if MODULE == "scanr" {
        series(path)?
    } else {
        embedded(&format!("{SITE}/{path}/{id}"), "#reader-data-placeholder")?["series"].take()
    };
    let (_, value) = group(&data["chapters"][id])?;
    let chest = MODULE == "lesporoiniens" && value.contains("imgchest");
    let url = if chest {
        format!(
            "{SITE}/api/imgchest-chapter-pages?id={}",
            clean(value.rsplit('/').next().ok_or(BAD)?)?
        )
    } else if MODULE == "scanr" && value.starts_with("https://img.teamscanr.fr/") {
        value.into()
    } else {
        if !value.starts_with('/') || value.starts_with("//") || value.contains("..") {
            return Err(DENIED.into());
        }
        format!(
            "{}{value}",
            if MODULE == "scanr" {
                "https://cubari.moe"
            } else {
                SITE
            }
        )
    };
    let data = xhr_json(&url)?;
    direct(
        array(&data)?
            .iter()
            .map(|row| image(SITE, required(if chest { &row["link"] } else { row })?))
            .collect::<ResultOf<Vec<_>>>()?,
    )
}
