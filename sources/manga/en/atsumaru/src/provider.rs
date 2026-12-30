//! Atsumaru.kt:169–253 and Dto.kt. Anonymous public endpoints only.
use crate::{ORIGINS, SITE, reader::*};
use std::collections::{BTreeMap, BTreeSet};

#[path = "catalog.rs"]
mod listings;
pub use listings::{catalog, filters};

#[derive(Default)]
pub struct Options;

impl Profile for Options {
    fn fields() -> Vec<Field> {
        vec![
            Field {
                key: "deduplicateChapters".into(),
                label: "Keep the highest-rated group for each chapter".into(),
                kind: "switch".into(),
                defaults: vec!["false".into()],
                ..Field::default()
            },
            Field {
                key: "excludedGroups".into(),
                label: "Exclude groups (comma-separated)".into(),
                kind: "text".into(),
                limit: Some(512),
                ..Field::default()
            },
        ]
    }
}

fn public(row: &Value) -> bool {
    !["isAdult", "hidden", "isLocked"]
        .iter()
        .any(|key| row.get(key).is_some_and(|v| v.as_bool() != Some(false)))
        && row["medium"].as_str() != Some("Novel")
        && row["mbContentRating"].as_str() != Some("Pornographic")
}

fn token(id: &str) -> ResultOf<&str> {
    if id.is_empty()
        || id.len() > 100
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(DENIED.into());
    }
    Ok(id)
}

fn slug(work: &str) -> ResultOf<&str> {
    token(work.strip_prefix("manga/").ok_or(DENIED)?)
}

pub fn validate(work: &str) -> ResultOf<()> {
    slug(work).map(|_| ())
}

fn cdn(raw: &str) -> ResultOf<String> {
    let relative = if raw.starts_with("https://") || raw.starts_with('/') {
        raw.strip_prefix(ORIGINS[1])
            .unwrap_or(raw)
            .strip_prefix("/static/")
            .ok_or(DENIED)?
    } else {
        raw
    };
    if relative.starts_with("promo/") {
        return Err("source.rate_limited".into());
    }
    if relative.len() > 1024
        || relative.split('/').any(|s| {
            s.is_empty()
                || s.starts_with('.')
                || !s
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        })
    {
        return Err(DENIED.into());
    }
    Ok(format!("{}/static/{relative}", ORIGINS[1]))
}

fn detail(work: &str) -> ResultOf<Value> {
    let id = slug(work)?;
    let mut data = xhr_json(&format!("{SITE}/api/manga/page?id={id}"))?;
    let row = data.get_mut("mangaPage").ok_or(BAD)?.take();
    if !public(&row) || row["id"].as_str() != Some(id) {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(work: &str) -> ResultOf<BookDetails> {
    let row = detail(work)?;
    let mut tags = vec![];
    if let Some(t) = row["type"].as_str() {
        tags.push(if t == "Manwha" {
            "Manhwa".into()
        } else {
            t.to_owned()
        });
    }
    for key in ["genres", "tags"] {
        if let Some(list) = row.get(key) {
            for item in array(list)? {
                let value = required(&item["name"])?.to_owned();
                if tags.len() >= 128 {
                    return Err(LIMIT.into());
                }
                if !tags.contains(&value) {
                    tags.push(value);
                }
            }
        }
    }
    let authors = array(&row["authors"])?
        .iter()
        .filter_map(|v| v["name"].as_str())
        .take(24)
        .collect::<Vec<_>>()
        .join(", ");
    Ok(BookDetails {
        key: format!("{SITE}/{work}"),
        title: required(&row["title"])?.into(),
        author: (!authors.is_empty()).then_some(authors),
        cover_url: row["poster"]["largeImage"]
            .as_str()
            .and_then(|v| cdn(v).ok()),
        description: row["synopsis"].as_str().map(str::to_owned),
        status: row["status"].as_str().map(str::to_owned),
        genres: tags,
    })
}

fn timestamp(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| {
            let s = v.as_str()?;
            s.parse()
                .ok()
                .or_else(|| mihon_illustrated::time::timestamp(s))
        })
        .filter(|&v| v > 0)
}

pub fn chapters(work: &str, n: u32) -> ResultOf<Index> {
    let id = slug(work)?;
    let page = detail(work)?;
    let mut publication = Publication::titled(required(&page["title"])?);
    let mut groups = BTreeMap::new();
    for row in array(&page["scanlators"])? {
        let name = required(&row["name"])?;
        let score = row["score"].as_i64().ok_or(BAD)?;
        if groups
            .insert(required(&row["id"])?, (name, score))
            .is_some()
        {
            return Err(BAD.into());
        }
    }
    let excluded = settings::get("excludedGroups")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect::<BTreeSet<_>>();
    let merge = settings::get("deduplicateChapters").as_deref() == Some("true");
    let list = xhr_json(&format!("{SITE}/api/manga/allChapters?mangaId={id}"))?;
    let mut unique = BTreeSet::new();
    let mut all = vec![];
    for entry in array(&list["chapters"])? {
        if !public(entry) {
            continue;
        }
        let key = token(required(&entry["id"])?)?;
        if !unique.insert(key) {
            return Err(BAD.into());
        }
        let group = entry["scanlationMangaId"]
            .as_str()
            .and_then(|g| groups.get(g))
            .copied();
        if group.is_some_and(|(label, _)| excluded.contains(&label.to_lowercase())) {
            continue;
        }
        let number = entry["number"]
            .as_f64()
            .filter(|v| v.is_finite() && v.abs() <= 1_000_000.0)
            .ok_or(BAD)?;
        let title = entry["title"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Chapter {number}"));
        let mut chapter = chapter(work, key, &title, Some(number as f32))?;
        chapter.date_upload = timestamp(&entry["createdAt"]);
        let (name, score) = group.unzip();
        publication.credit(&chapter, name);
        all.push((number, score, name, chapter));
    }
    all.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| if merge { b.1.cmp(&a.1) } else { a.2.cmp(&b.2) })
            .then_with(|| b.3.date_upload.cmp(&a.3.date_upload))
            .then_with(|| a.3.key.cmp(&b.3.key))
    });
    if merge {
        all.dedup_by(|a, b| a.0 == b.0);
    }
    let chapters = if n == 1 {
        all.into_iter().map(|(_, _, _, row)| row).collect()
    } else {
        vec![]
    };
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(work: &str, key: &str) -> ResultOf<Images> {
    let id = slug(work)?;
    let key = token(key)?;
    let data = xhr_json(&format!(
        "{SITE}/api/read/chapter?mangaId={id}&chapterId={key}"
    ))?;
    let selected = &data["readChapter"];
    if !public(selected)
        || selected
            .get("mangaId")
            .is_some_and(|value| value.as_str() != Some(id))
        || selected
            .get("chapterId")
            .is_some_and(|value| value.as_str() != Some(key))
    {
        return Err(DENIED.into());
    }
    let rows = array(&selected["pages"])?;
    if rows.is_empty() || rows.len() > 1024 {
        return Err(BAD.into());
    }
    // A promo page is a limit response. Do not request another endpoint,
    // retry the chapter, or treat an advertisement as the selected page.
    rows.iter()
        .map(|p| cdn(required(&p["image"])?))
        .collect::<ResultOf<_>>()
        .map(Images::Direct)
}
