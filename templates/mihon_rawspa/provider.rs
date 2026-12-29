//! Keiyoushi RawSpa.kt, Dto.kt, Filters.kt (Apache-2.0).
use crate::{READER_PREFIX, SITE, TITLE_PREFIX, reader::*};
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Most viewed", "most_viewed"),
        ("Recently updated", ""),
        ("Most viewed today", "most_viewed_today"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![STATUS.definition(), SORT.definition()]
}

fn manga_id(path: &str) -> ResultOf<&str> {
    decimal(path.strip_prefix(TITLE_PREFIX).ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    manga_id(path).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(path) = q.strip_prefix(SITE).and_then(|s| s.strip_prefix('/')) {
        let id = path
            .strip_prefix(TITLE_PREFIX)
            .or_else(|| path.strip_prefix(READER_PREFIX))
            .and_then(|rest| rest.split('/').next())
            .ok_or(DENIED)?;
        let mut books = vec![];
        if n == 1 {
            let d = details(&format!("{TITLE_PREFIX}{}", decimal(id)?))?;
            books.push(BookItem {
                key: d.key,
                title: d.title,
                author: d.author,
                cover_url: d.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let route = if mode == "latest" {
        format!("latest-manga?page={n}")
    } else if !q.is_empty() {
        format!("search?query={}&page={n}", encode_query_component(q))
    } else {
        let status = STATUS.selected(filters)?.unwrap_or_default();
        let sort = SORT.selected(filters)?.unwrap_or("most_viewed");
        format!("genre/all?status={status}&sort={sort}&page={n}")
    };
    let data = json(&format!("{SITE}/spa/{route}"))?;
    let mut books = vec![];
    for row in array(&data["manga_list"])? {
        let id = row["manga_id"].as_u64().ok_or(BAD)?;
        books.push(book(
            &format!("{TITLE_PREFIX}{id}"),
            required(&row["manga_name"])?,
            row["manga_cover_img"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["pagi"]["button"]["next"].as_i64().ok_or(BAD)? > 0,
    })
}

fn work(path: &str) -> ResultOf<Value> {
    let id = manga_id(path)?;
    let data = json(&format!("{SITE}/spa/manga/{id}"))?;
    if data["detail"]["manga_id"].as_u64().ok_or(BAD)?.to_string() != id {
        return Err(DENIED.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = work(path)?;
    let row = &data["detail"];
    let authors = array(&data["authors"])?
        .iter()
        .filter_map(|a| a["author_name"].as_str())
        .collect::<Vec<_>>();
    let genres = array(&data["tags"])?
        .iter()
        .filter_map(|a| a["tag_name"].as_str().map(str::to_owned))
        .collect();
    let src = row["manga_cover_img_full"]
        .as_str()
        .or_else(|| row["manga_cover_img"].as_str());
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["manga_name"])?.into(),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        cover_url: cover(src),
        description: row["manga_description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|el| el.text()),
        status: row["manga_status"]
            .as_bool()
            .map(|done| if done { "Completed" } else { "Ongoing" }.into()),
        genres,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let data = work(path)?;
        for row in array(&data["chapters"])? {
            let number = row["chapter_number"].as_f64().ok_or(BAD)?;
            let id = number.to_string();
            let name = match row["chapter_title"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
            {
                Some(title) => format!("Ch. {id} - {title}"),
                None => format!("Chapter {id}"),
            };
            chapters.push(chapter(path, &id, &name, Some(number as f32))?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = json(&format!("{SITE}/spa/manga/{}/{id}", manga_id(path)?))?;
    let detail = &data["chapter_detail"];
    let server = required(&detail["server"])?;
    let doc = Node::parse(required(&detail["chapter_content"])?)?;
    let mut urls = vec![];
    for img in doc.select("img[data-src]")? {
        urls.push(image(server, &img.attr("data-src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
