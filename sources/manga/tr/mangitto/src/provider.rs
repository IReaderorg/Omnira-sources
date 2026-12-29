use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const ADULT: Select<'static> = Select {
    id: "adult",
    label: "Yetişkinlere yönelik içerik",
    options: &[("Hayır", ""), ("Evet", "true")],
};
const COMPLETED: Select<'static> = Select {
    id: "completed",
    label: "Tamamlanmış seri",
    options: &[("Hayır", ""), ("Evet", "true")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        ADULT.definition(),
        COMPLETED.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Manga Türü".into(),
        },
        FilterDef::Text {
            id: "score".into(),
            label: "Minimum Puan".into(),
        },
        FilterDef::Text {
            id: "date".into(),
            label: "Yayın Tarihi".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let skip = (u64::from(n) - 1) * 50;
    let base = format!("{SITE}/api/manga");
    let (url, key) = match mode {
        "popular" => (format!("{base}/populer?skip={skip}&take=50"), "mangas"),
        "latest" => (format!("{base}/latest?skip={skip}&take=50"), "chapters"),
        _ => {
            let mut url = format!("{base}/search?page={n}&q={}", encode(q));
            let genres = filter_text(filters, "genres");
            if !genres.is_empty() {
                url.push_str(&format!("&genres={}", encode(genres)));
            }
            if ADULT.selected(filters)? == Some("true") {
                url.push_str("&isAdult=true");
            }
            if COMPLETED.selected(filters)? == Some("true") {
                url.push_str("&isFinished=true");
            }
            for (key, param) in [("score", "meanScore"), ("date", "releaseDate")] {
                let value = filter_text(filters, key);
                if !value.is_empty() {
                    url.push_str(&format!("&{param}={}", encode(value)));
                }
            }
            (url, "hits")
        }
    };
    let v = json(&url)?;
    let rows = array(&v[key])?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for item in rows {
        let row = match key {
            "chapters" => &item["manga"],
            "hits" => &item["document"],
            _ => item,
        };
        let path = format!("manga/{}", required(&row["slug"])?);
        validate(&path)?;
        if seen.insert(path.clone()) {
            books.push(book(
                &path,
                required(&row["title"])?,
                row["coverImage"].as_str(),
            )?);
        }
    }
    let has_next_page = if key == "hits" {
        u64::from(n) * 42 < v["estimatedTotalHits"].as_u64().ok_or(BAD)?
    } else {
        skip + (rows.len() as u64) < v["total"].as_u64().ok_or(BAD)?
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = json(&format!("{SITE}/api/{path}"))?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: None,
        description: row["description"].as_str().map(str::to_owned),
        status: row["status"].as_str().map(str::to_owned),
        cover_url: cover(row["coverImage"].as_str()),
        genres: array(&row["genres"])?
            .iter()
            .filter_map(|g| g["name"].as_str().map(str::to_owned))
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    for _ in 0..8 {
        let data = json(&format!(
            "{SITE}/api/{path}/chapters?skip={}&take=50",
            chapters.len()
        ))?;
        let rows = array(&data["chapters"])?;
        if rows.len() > 50 {
            return Err(LIMIT.into());
        }
        for row in rows {
            let number = row["chapter"].as_f64().ok_or(BAD)? as f32;
            if !number.is_finite() {
                return Err(BAD.into());
            }
            chapters.push(chapter(
                path,
                &number.to_string(),
                &format!("Bölüm {number}"),
                Some(number),
            )?);
        }
        if chapters.len() as u64 >= data["total"].as_u64().ok_or(BAD)? {
            chapters.reverse();
            return Ok(ChapterPage {
                chapters,
                has_next_page: false,
            });
        }
        if rows.is_empty() {
            return Err(BAD.into());
        }
    }
    Err(LIMIT.into())
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let v = json(&format!("{SITE}/api/{path}/{id}"))?;
    let upload = array(&v["uploads"])?.first().ok_or(BAD)?;
    let team = required(&upload["fansubId"])?;
    work_path(team, "")?;
    let count = upload["fileLength"].as_u64().ok_or(BAD)?;
    if !(1..=1024).contains(&count) {
        return Err(LIMIT.into());
    }
    let cdn = required(&v["cdn"])?;
    let urls = (1..=count)
        .map(|n| image(SITE, &format!("{cdn}/{path}/{id}/{n}-{team}.webp")))
        .collect::<ResultOf<_>>()?;
    Ok(Images::Direct(urls))
}
