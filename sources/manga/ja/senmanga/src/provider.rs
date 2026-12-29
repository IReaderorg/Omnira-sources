use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("All", ""),
        ("Manga", "Manga"),
        ("Manhua", "Manhua"),
        ("Manhwa", "Manhwa"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "Ongoing"),
        ("Completed", "Completed"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order",
    options: &[
        ("Default", ""),
        ("A-Z", "A-Z"),
        ("Z-A", "Z-A"),
        ("Update", "Update"),
        ("Added", "Added"),
        ("Popular", "Popular"),
        ("Rating", "Rating"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![TYPE.definition(), STATUS.definition(), ORDER.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    let url = match mode {
        "popular" => format!("{SITE}/api/directory?order=Popular&page={n}"),
        "latest" if n > 1 => {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        "latest" => format!("{SITE}/api/home"),
        _ => {
            let mut search = format!("{SITE}/api/directory?page={n}");
            if !q.is_empty() {
                search.push_str(&format!("&s={}", encode(q)));
            }
            for (key, value) in [
                ("type", TYPE.selected(filters)?),
                ("status", STATUS.selected(filters)?),
                ("order", ORDER.selected(filters)?),
            ] {
                if let Some(v) = value {
                    search.push_str(&format!("&{key}={v}"));
                }
            }
            search
        }
    };
    let data = xhr_json(&url)?;
    for row in array(&data["series"])? {
        let path = format!("manga/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["cover"].as_str(),
        )?);
    }
    let has_next_page = mode != "latest"
        && data["currentPage"].as_u64().unwrap_or(1) < data["totalPages"].as_u64().unwrap_or(1);
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let row = xhr_json(&format!("{SITE}/api/{path}"))?;
    if required(&row["slug"])? != path.strip_prefix("manga/").ok_or(DENIED)? {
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
        status: row["status"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        cover_url: cover(row["cover"].as_str()),
        genres: row["genre"]
            .as_str()
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let row = series(path)?;
        if !row["chapterList"].is_null() {
            for item in array(&row["chapterList"])? {
                let slug = required(&item["url"])?;
                work_path(slug, "")?;
                chapters.push(chapter(
                    path,
                    slug,
                    required(&item["title"])?,
                    slug.parse().ok(),
                )?);
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?;
    let data = xhr_json(&format!("{SITE}/api/read/{slug}/{id}"))?;
    let urls = array(&data["pages"])?
        .iter()
        .map(|item| image(SITE, required(item)?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
