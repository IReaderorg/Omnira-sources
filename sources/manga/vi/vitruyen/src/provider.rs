//! ViTruyen.kt, Dto.kt and Filters.kt. Only the site's public guest reader.
//! Never request member chapter content or attempt a session refresh.
use crate::{API, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Trạng thái",
    options: &[
        ("Tất cả", ""),
        ("Đang ra", "ongoing"),
        ("Hoàn thành", "completed"),
    ],
};
pub fn filters() -> Vec<FilterDef> {
    vec![STATUS.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if matches!(
        path,
        "the-loai" | "tim-kiem" | "bang-xep-hang" | "lich-phat-hanh" | "nhom-dich" | "bookmark"
    ) || path.contains('/')
        || path.contains('%')
    {
        return Err(DENIED.into());
    }
    work_path(path, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        let path = local_path(q)?;
        let slug = path.split('/').next().ok_or(DENIED)?;
        return Ok(one_book(details(slug)?));
    }
    let route = if q.is_empty() {
        let sort = if mode == "popular" { "view" } else { "latest" };
        let mut path = format!("the-loai/dang-hot?page={n}&sort={sort}");
        if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
            path.push_str(&format!("&status={status}"))
        }
        path
    } else {
        format!("search?q={}&page={n}", encode(q))
    };
    let data = xhr_json(&format!("{API}/api/next/{route}"))?;
    if data["page"] != n {
        return Err(BAD.into());
    }
    let mut books = vec![];
    for row in array(&data["items"])? {
        let slug = required(&row["slug"])?;
        validate(slug)?;
        books.push(book(slug, required(&row["name"])?, row["image"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["total_pages"].as_u64().ok_or(BAD)? > u64::from(n),
    })
}

fn series(path: &str) -> ResultOf<Value> {
    validate(path)?;
    let data = xhr_json(&format!("{API}/api/next/manga/{path}"))?;
    if data["slug"] != path {
        return Err(DENIED.into());
    }
    Ok(data)
}
pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = series(path)?;
    let description = data["descriptionHtml"]
        .as_str()
        .or_else(|| data["description"].as_str())
        .map(|s| Node::parse(s).map(|node| node.text().trim().to_owned()))
        .transpose()?;
    let genres = data["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|category| category["name"].as_str().map(str::to_owned))
        .collect();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&data["name"])?.to_owned(),
        author: None,
        cover_url: cover(data["image"].as_str()),
        description,
        genres,
        status: data["isCompleted"].as_bool().map(|done| {
            if done {
                "Completed".into()
            } else {
                "Ongoing".into()
            }
        }),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut chapters = vec![];
    if n == 1 {
        let data = series(path)?;
        publication = Publication::titled(required(&data["name"])?);
        let mut dates = vec![];
        let prefix = format!("{path}/");
        for ch in array(&data["chapters"])? {
            let url = required(&ch["readUrl"])?.trim_matches('/');
            let id = url.strip_prefix(&prefix).ok_or(DENIED)?;
            if id.contains('/') || id.contains('%') {
                return Err(DENIED.into());
            }
            work_path(id, "")?;
            chapters.push(chapter(path, id, required(&ch["name"])?, None)?);
            dates.push(ch["publishedAt"].as_str().unwrap_or_default().to_owned())
        }
        upload_dates(&mut chapters, &dates)
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let base = format!("{SITE}/{path}");
    let doc = document(&format!("{base}/{id}"))?;
    let mut urls = vec![];
    for img in doc.select("img.v2-reader-page-image")? {
        let src = img.attr("src").ok_or(BAD)?;
        urls.push(image(&base, src.trim())?)
    }
    if urls.is_empty() {
        return Err(DENIED.into());
    }
    Ok(Images::Direct(urls))
}
