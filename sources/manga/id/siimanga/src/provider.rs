use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Popular", "popular"),
        ("Latest update", "latest"),
        ("Rating", "rating"),
        ("Newly added", "new"),
        ("Title A-Z", "title"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ONGOING"),
        ("Completed", "COMPLETED"),
        ("Hiatus", "HIATUS"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("All", ""),
        ("Manga", "MANGA"),
        ("Manhwa", "MANHWA"),
        ("Manhua", "MANHUA"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        TYPE.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genres".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.ends_with('/') {
        return Err(DENIED.into());
    }
    work_path(path, "komik/")
}

fn comic(path: &str) -> ResultOf<String> {
    Ok(format!(
        "{SITE}/api/v1/comic/{}",
        path.strip_prefix("komik/")
            .ok_or(DENIED)?
            .trim_end_matches('/')
    ))
}

fn thumbnail(row: &Value) -> Option<&str> {
    row["cover"]["url"].as_str().filter(|s| !s.contains('?'))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q
        .strip_prefix(&format!("{SITE}/komik/"))
        .or_else(|| q.strip_prefix("https://siikomik.id/komik/"))
    {
        let path = format!("komik/{}/", link.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/api/v1/comic?limit=50&page={n}");
    match mode {
        "latest" => url.push_str("&sort=latest"),
        "popular" => url.push_str("&sort=popular"),
        _ => {
            if !q.trim().is_empty() {
                url.push_str(&format!("&q={}", encode(q.trim())));
            }
            url.push_str(&format!(
                "&sort={}",
                SORT.selected(filters)?.unwrap_or("popular")
            ));
            for opt in [STATUS, TYPE] {
                if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                    url.push_str(&format!("&{}={value}", opt.id));
                }
            }
            let terms = filter_text(filters, "genre");
            if !terms.is_empty() {
                let data = json(&format!("{SITE}/api/v1/terms"))?;
                for term in terms.split(',').map(str::trim) {
                    let tag = array(&data["items"])?
                        .iter()
                        .find(|tag| tag["name"] == term || tag["slug"] == term)
                        .ok_or(UNSUPPORTED)?;
                    url.push_str(&format!("&genre={}", encode(required(&tag["slug"])?)));
                }
            }
        }
    }
    let body = json(&url)?;
    let mut books = vec![];
    for row in array(&body["items"])? {
        let path = format!("komik/{}/", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(&path, required(&row["title"])?, thumbnail(row))?);
    }
    Ok(BookPage {
        books,
        has_next_page: !body["nextCursor"].is_null(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let row = chapter_json(&comic(path)?, &key)?;
    let parent = path
        .strip_prefix("komik/")
        .ok_or(DENIED)?
        .trim_end_matches('/');
    if row.get("slug").is_some_and(|v| v != parent) {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    for name in row["type"].as_str().into_iter().chain(
        row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str),
    ) {
        if !genres.iter().any(|g: &String| g.eq_ignore_ascii_case(name)) {
            genres.push(name.into());
        }
    }
    Ok(BookDetails {
        key,
        title: required(&row["title"])?.into(),
        genres,
        author: None,
        description: row["synopsis"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|html| html.text()),
        cover_url: cover(thumbnail(&row)),
        status: row["status"].as_str().map(str::to_owned),
    })
}

fn public_access(row: &Value) -> bool {
    row.get("locked").is_none_or(|flag| flag == false)
        && (row["access"].is_null() || row["access"] == "FREE")
        && row.get("price").is_none_or(|price| price == 0)
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = chapter_json(
        &format!("{}/chapters", comic(path)?),
        &format!("{SITE}/{path}"),
    )?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["items"])? {
        // Keep paid and member entries out of the public chapter index. A
        // schedule alone is insufficient until the server reports free access.
        if row["locked"] != false || !public_access(row) {
            continue;
        }
        let slug = required(&row["slug"])?;
        work_path(slug, "")?;
        let mut title = required(&row["name"])?.to_owned();
        if let Ok(sub) = required(&row["title"]) {
            title.push_str(&format!(" - {sub}"));
        }
        dates.push(row["publishedAt"].as_str().unwrap_or_default().to_owned());
        chapters.push(chapter(
            path,
            slug,
            &title,
            row["number"].as_f64().map(|num| num as f32),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{}/{id}/pages", comic(path)?);
    let v = chapter_json(&url, &format!("{SITE}/{path}{id}/"))?;
    if !public_access(&v) {
        return Err(DENIED.into());
    }
    let mut pages = vec![];
    for row in array(&v["pages"])? {
        if !public_access(row) {
            return Err(DENIED.into());
        }
        let src = image(SITE, required(&row["url"])?)?;
        if origin(&src)? != SITE {
            return Err(DENIED.into());
        }
        pages.push(src);
    }
    Ok(Images::Temporary(pages))
}
