use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("Popülerlik", "totalViews,desc"),
        ("Yeni eklenen", "createdAt,desc"),
        ("A-Z", "title,asc"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tür",
    options: &[
        ("Tümü", ""),
        ("Manga", "MANGA"),
        ("Manhwa", "MANHWA"),
        ("Manhua", "MANHUA"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Tümü", ""),
        ("Devam Ediyor", "DEVAM_EDIYOR"),
        ("Tamamlandı", "TAMAMLANDI"),
        ("Durakladı", "DURAKLADI"),
        ("Bırakıldı", "BIRAKILDI"),
    ],
};
const FREE: Select<'static> = Select {
    id: "free",
    label: "Sadece ücretsiz seriler",
    options: &[("Hayır", ""), ("Evet", "true")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        TYPE.definition(),
        STATUS.definition(),
        FREE.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Türler".into(),
        },
    ]
}

fn latest(n: u32) -> ResultOf<BookPage> {
    if n > 8 {
        return Err(LIMIT.into());
    }
    let base = format!("{SITE}/api/chapters/new?limit=60");
    let mut url = base.clone();
    let mut cursors = std::collections::BTreeSet::new();
    for page in 1..=n {
        let response = json(&url)?;
        let data = &response["data"];
        let next = data["nextCursor"]
            .as_str()
            .filter(|s| !s.is_empty() && data["isEnd"] == false);
        if page == n {
            let mut books = vec![];
            let mut seen = std::collections::BTreeSet::new();
            for row in array(&data["items"])?
                .iter()
                .filter(|v| v["contentKind"] == "IMAGE_CHAPTER")
            {
                let path = format!("seri/{}", required(&row["seriesSlug"])?);
                validate(&path)?;
                if seen.insert(path.clone()) {
                    books.push(book(
                        &path,
                        required(&row["seriesTitle"])?,
                        row["coverUrl"].as_str(),
                    )?);
                }
            }
            return Ok(BookPage {
                books,
                has_next_page: next.is_some(),
            });
        }
        let cursor = next.ok_or(BAD)?;
        if cursor.len() > 512 || !cursors.insert(cursor.to_owned()) {
            return Err(BAD.into());
        }
        url = format!("{base}&cursor={}", encode(cursor));
    }
    Err(BAD.into())
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "seri/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/seri/")) {
        let path = format!("seri/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if mode == "latest" {
        return latest(n);
    }
    let mut args = vec![];
    if !q.trim().is_empty() {
        args.push(format!("search={}", encode(q.trim())));
    }
    for opt in [TYPE, STATUS] {
        if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("{}={}", opt.id, encode(value)));
        }
    }
    let genres = filter_text(filters, "genre");
    if !genres.is_empty() {
        args.push(format!("includeGenres={}", encode(genres)));
    }
    if FREE.selected(filters)? == Some("true") {
        args.push("onlyFree=true".into());
    }
    let sort = SORT
        .selected(filters)?
        .filter(|s| !s.is_empty())
        .unwrap_or("totalViews,desc");
    let (key, direction) = sort.split_once(',').ok_or(BAD)?;
    args.push(format!(
        "page={n}&limit=24&sortBy={key}&sortOrder={direction}&contentKind=IMAGE_CHAPTER"
    ));
    let response = json(&format!("{SITE}/api/series?{}", args.join("&")))?;
    let data = &response["data"];
    let mut books = vec![];
    for row in array(&data["series"])? {
        let path = format!("seri/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["coverImageUrl"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["page"].as_u64() < data["totalPages"].as_u64(),
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("seri/").ok_or(DENIED)?;
    let mut v = json(&format!("{SITE}/api/series/slug/{slug}"))?;
    let row = v["data"]["series"].take();
    if row["slug"] != slug {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: None,
        cover_url: cover(row["coverImageUrl"].as_str()),
        description: row["description"].as_str().map(str::to_owned),
        status: row["status"].as_str().map(str::to_owned),
        genres: row["type"]
            .as_str()
            .into_iter()
            .chain(
                row["genres"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|g| g["name"].as_str()),
            )
            .map(str::to_owned)
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let row = series(path)?;
    let key = required(&row["id"])?;
    work_path(key, "")?;
    let data = json(&format!(
        "{SITE}/api/chapters/series/{key}?limit=2000&sortBy=chapterNumber&sortOrder=desc"
    ))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["data"]["chapters"])?
        .iter()
        .filter(|v| v["canRead"] == true)
    {
        let id = required(&row["id"])?;
        work_path(id, "")?;
        let number = row["chapterNumber"].as_f64().ok_or(BAD)?;
        let mut title = format!("Bölüm {number}");
        if let Ok(extra) = required(&row["title"])
            && !extra.to_lowercase().starts_with("chapter ")
        {
            title.push_str(&format!(" - {extra}"));
        }
        dates.push(row["publishedAt"].as_str().unwrap_or_default().to_owned());
        chapters.push(chapter(path, id, &title, Some(number as f32))?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let v = json(&format!("{SITE}/api/chapters/{id}?increment_view=false"))?;
    Ok(Images::Direct(
        array(&v["data"]["imageUrls"])?
            .iter()
            .map(|src| image(SITE, required(src)?))
            .collect::<ResultOf<_>>()?,
    ))
}
