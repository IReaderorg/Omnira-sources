use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Latest Updates", "latest"),
        ("New Series", "new_manga"),
        ("Popularity", "popularity"),
        ("Rating", "rating"),
        ("A-Z", "title"),
    ],
};
const SORT_ORDER: Select<'static> = Select {
    id: "sort_order",
    label: "Order",
    options: &[("Descending", "desc"), ("Ascending", "asc")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
    ],
};
const MIN_CHAPTERS: Select<'static> = Select {
    id: "min_chapters",
    label: "Chapters",
    options: &[
        ("All", ""),
        ("10+", "10"),
        ("50+", "50"),
        ("100+", "100"),
        ("200+", "200"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        SORT_ORDER.definition(),
        STATUS.definition(),
        MIN_CHAPTERS.definition(),
        FilterDef::Text {
            id: "format".into(),
            label: "Format".into(),
        },
        FilterDef::Text {
            id: "type".into(),
            label: "Type".into(),
        },
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
        FilterDef::Text {
            id: "theme".into(),
            label: "Theme".into(),
        },
        FilterDef::Text {
            id: "subformat".into(),
            label: "Sub-format".into(),
        },
    ]
}

const FORMAT: &[(&str, &str)] = &[
    ("Manga", "manga"),
    ("Manhwa", "manhwa"),
    ("Manhua", "manhua"),
];
const TYPE: &[(&str, &str)] = &[("Project", "project"), ("Mirror", "mirror")];
const SUBFORMAT: &[(&str, &str)] = &[
    ("Long Strip", "long-strip"),
    ("Web Comic", "web-comic"),
    ("Adaptation", "adaptation-2"),
    ("Full Color", "full-color"),
];

fn codes(terms: &str, options: &[(&str, &str)]) -> ResultOf<Vec<String>> {
    terms
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|term| {
            options
                .iter()
                .find(|(label, value)| *label == term || *value == term)
                .map(|(_, value)| value.to_string())
                .ok_or_else(|| UNSUPPORTED.into())
        })
        .collect()
}

const API: &str = "https://api.shinigami.io/v1";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "series/")
}

fn terms(input: &str, name: &str) -> ResultOf<Vec<String>> {
    if input.is_empty() {
        return Ok(vec![]);
    }
    let tags = json(&format!(
        "{API}/taxonomy/list?type={name}&limit=100&offset=0"
    ))?;
    let options = array(&tags["data"])?
        .iter()
        .map(|tag| Ok((required(&tag["name"])?, required(&tag["slug"])?)))
        .collect::<ResultOf<Vec<_>>>()?;
    codes(input, &options)
}

fn poster(row: &Value) -> Option<&str> {
    row["cover_image_url"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| row["cover_portrait_url"].as_str())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some((host, link)) = q
        .strip_prefix("https://")
        .and_then(|s| s.split_once("/series/"))
        && (host == "shinigami.mx" || host.ends_with(".shinigami.mx"))
        && !host.contains('/')
    {
        let path = format!("series/{}", link.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!(
        "{API}/manga/list?offset={}&limit=30",
        (u64::from(n) - 1) * 30
    );
    match mode {
        "popular" => url.push_str("&sort=popularity"),
        "latest" => url.push_str("&sort=latest"),
        _ => {
            if !q.is_empty() {
                url.push_str(&format!("&q={}", encode(q)));
            }
            let sort = SORT.selected(filters)?.unwrap_or("latest");
            let order = if sort == "title" {
                "asc"
            } else {
                SORT_ORDER.selected(filters)?.unwrap_or("desc")
            };
            url.push_str(&format!("&sort={sort}&sort_order={order}"));
            for (name, values) in [
                ("format", codes(filter_text(filters, "format"), FORMAT)?),
                ("type", codes(filter_text(filters, "type"), TYPE)?),
                (
                    "status",
                    STATUS
                        .selected(filters)?
                        .map(String::from)
                        .into_iter()
                        .collect(),
                ),
                ("genre", terms(filter_text(filters, "genre"), "genre")?),
                ("theme", terms(filter_text(filters, "theme"), "theme")?),
                (
                    "subformat",
                    codes(filter_text(filters, "subformat"), SUBFORMAT)?,
                ),
                (
                    "min_chapters",
                    MIN_CHAPTERS
                        .selected(filters)?
                        .map(String::from)
                        .into_iter()
                        .collect(),
                ),
            ] {
                let value = values.join(",");
                if !value.is_empty() {
                    url.push_str(&format!("&{name}={}", encode(&value)));
                }
            }
        }
    }
    let v = json(&url)?;
    let mut books = vec![];
    for row in array(&v["data"])? {
        let path = format!("series/{}", required(&row["manga_id"])?);
        validate(&path)?;
        books.push(book(&path, required(&row["title"])?, poster(row))?);
    }
    Ok(BookPage {
        books,
        has_next_page: v["meta"]["has_next"] == true,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let v = json(&format!(
        "{API}/manga/detail/{}",
        path.strip_prefix("series/").ok_or(BAD)?
    ))?;
    let row = &v["data"];
    if row
        .get("manga_id")
        .is_some_and(|value| value.as_str() != path.strip_prefix("series/"))
    {
        return Err(DENIED.into());
    }
    let labels = |names: &[&str]| {
        names
            .iter()
            .flat_map(|name| row["taxonomy"][*name].as_array().into_iter().flatten())
            .filter_map(|tag| tag["name"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let people = labels(&["Author", "Artist"]);
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        cover_url: cover(poster(row)),
        author: (!people.is_empty()).then(|| people.join(", ")),
        genres: labels(&["Genre", "Format"]),
        description: row["description"].as_str().map(str::to_owned),
        status: match row["status"].as_u64() {
            Some(1) => Some("Ongoing".into()),
            Some(2) => Some("Completed".into()),
            Some(3) => Some("Hiatus".into()),
            _ => None,
        },
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let base = format!(
        "{API}/chapter/{}/list",
        path.strip_prefix("series/").ok_or(BAD)?
    );
    let mut url = base.clone();
    let mut cursors = std::collections::BTreeSet::new();
    let mut chapters = vec![];
    let mut dates = vec![];
    for _ in 0..8 {
        let v = json(&url)?;
        for row in array(&v["data"])? {
            let id = required(&row["chapter_id"])?;
            work_path(id, "")?;
            let num = row["chapter_number"].as_f64().ok_or(BAD)?;
            let name = row["chapter_title"].as_str().unwrap_or_default();
            dates.push(row["release_date"].as_str().unwrap_or_default().to_owned());
            if row
                .get("manga_id")
                .is_some_and(|v| v.as_str() != path.strip_prefix("series/"))
            {
                return Err(DENIED.into());
            }
            chapters.push(chapter(
                path,
                id,
                &format!("Chapter {num} {name}"),
                Some(num as f32),
            )?);
            if chapters.len() > 4096 {
                return Err(LIMIT.into());
            }
        }
        let meta = &v["meta"];
        if !meta["has_next"].as_bool().ok_or(BAD)? {
            upload_dates(&mut chapters, &dates);
            return Ok(ChapterPage {
                chapters,
                has_next_page: false,
            });
        }
        let cursor = required(&meta["next_cursor"])?;
        if cursor.len() > 512 || !cursors.insert(cursor.to_owned()) {
            return Err(BAD.into());
        }
        url = format!("{base}?cursor={}", encode(cursor));
    }
    Err(LIMIT.into())
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let v = json(&format!("{API}/chapter/detail/{id}"))?;
    let data = &v["data"];
    let parent = path.strip_prefix("series/").ok_or(DENIED)?;
    for row in [data, &data["chapter"]] {
        if row.get("chapter_id").is_some_and(|v| v != id)
            || row.get("manga_id").is_some_and(|v| v != parent)
        {
            return Err(DENIED.into());
        }
    }
    let base = required(&data["base_url"])?;
    let base_origin = origin(&format!("{base}/"))?.to_owned();
    let dir = data["chapter"]["path"].as_str().ok_or(BAD)?;
    let mut urls = vec![];
    for filename in array(&data["chapter"]["data"])? {
        let url = image(SITE, &format!("{base}{dir}{}", required(filename)?))?;
        if origin(&url)? != base_origin {
            return Err(DENIED.into());
        }
        urls.push(url);
    }
    Ok(Images::Direct(urls))
}
