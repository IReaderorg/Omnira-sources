use crate::{IMAGE_SITE, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TARGET: Select<'static> = Select {
    id: "target",
    label: "검색 대상",
    options: &[
        ("제목", "title"),
        ("작가", "artist"),
        ("캐릭터", "character"),
        ("태그", "tag"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬",
    options: &[
        ("최신순", "created_at"),
        ("주간 BEST", "week"),
        ("월간 BEST", "month"),
        ("조회수순", "view"),
        ("오래된순", "oldest"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![TARGET.definition(), SORT.definition()]
}

fn id(path: &str) -> ResultOf<&str> {
    decimal(path.strip_prefix("manga/").ok_or(DENIED)?)
}

pub fn validate(path: &str) -> ResultOf<()> {
    id(path).map(|_| ())
}

fn data(path: &str) -> ResultOf<Value> {
    let row = xhr_json(&format!("{SITE}/api/{path}"))?;
    if row["id"].as_u64().ok_or(BAD)?.to_string() != id(path)? {
        return Err(BAD.into());
    }
    Ok(row)
}

fn asset(src: &str) -> ResultOf<String> {
    let url = omnira_source_sdk::host::utilities::join(IMAGE_SITE, src.trim())?;
    if origin(&url)? != IMAGE_SITE {
        return Err(DENIED.into());
    }
    Ok(url)
}

fn thumbnail(row: &Value) -> Option<String> {
    asset(row["image"].as_str()?).ok()
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/manga/")) {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let sort = match mode {
        "popular" => "view",
        "latest" => "created_at",
        _ => SORT.selected(filters)?.unwrap_or("created_at"),
    };
    let base = if q.is_empty() {
        format!("{SITE}/api/manga?")
    } else {
        let mut target = TARGET.selected(filters)?.unwrap_or("title");
        let mut term = q.to_owned();
        for (suffix, namespace) in [(" ♀", "female"), (" ♂", "male")] {
            if let Some(value) = q.strip_suffix(suffix) {
                target = "tag";
                term = format!("{namespace}:{}", value.trim());
            }
        }
        if target == "tag" {
            term = term.replace(' ', "_");
        }
        format!("{SITE}/api/manga/search?type={target}&q={}&", encode(&term))
    };
    let response = xhr_json(&format!("{base}page={n}&limit=30&sort={sort}"))?;
    let mut books = vec![];
    for row in array(&response["posts"])? {
        let path = format!("manga/{}", row["id"].as_u64().ok_or(BAD)?);
        books.push(book(
            &path,
            required(&row["title"])?,
            thumbnail(row).as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) * 30 < response["total"].as_u64().ok_or(BAD)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = data(path)?;
    let mut genres = vec![];
    let mut tags = std::collections::BTreeMap::<&str, Vec<String>>::new();
    if !row["tags"].is_null() {
        for item in array(&row["tags"])? {
            let tag = required(item)?;
            let (kind, name) = tag.split_once(':').unwrap_or(("", tag));
            let value = name.replace('_', " ");
            match kind {
                "artist" | "group" | "series" | "character" | "type" => {
                    tags.entry(kind).or_default().push(value)
                }
                "female" => genres.push(format!("{value} ♀")),
                "male" => genres.push(format!("{value} ♂")),
                _ => genres.push(value),
            }
        }
    }
    let mut info = vec![];
    for (kind, label) in [
        ("series", "Series"),
        ("character", "Characters"),
        ("group", "Groups"),
        ("type", "Type"),
    ] {
        if let Some(values) = tags.get(kind) {
            info.push(format!("{label}: {}", values.join(", ")));
        }
    }
    if let Some(pages) = row["images"].as_array().filter(|p| !p.is_empty()) {
        info.push(format!("Pages: {}", pages.len()));
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        author: tags
            .get("artist")
            .or_else(|| tags.get("group"))
            .map(|s| s.join(", ")),
        description: (!info.is_empty()).then(|| info.join("\n")),
        status: Some("Completed".into()),
        cover_url: cover(thumbnail(&row).as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut dates = vec![];
    let mut chapters = vec![];
    if n == 1 {
        let mut row = data(path)?;
        if !array(&row["images"])?.is_empty() {
            let item = chapter(path, id(path)?, "Chapter", None)?;
            publication.title = row["title"].as_str().map(str::to_owned);
            if let Some(tags) = row["tags"].as_array() {
                let groups = tags
                    .iter()
                    .filter_map(|s| s.as_str()?.strip_prefix("group:"))
                    .map(|name| name.replace('_', " "))
                    .collect::<Vec<_>>();
                publication.credit(&item, Some(&groups.join(", ")));
            }
            dates.push(row["created_at"].as_str().unwrap_or_default().to_owned());
            // The single chapter and all of its pages belong to this exact response.
            publication.current_index = Some(row["images"].take());
            chapters.push(item);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        publication,
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
    })
}

pub fn images(selected: &Selection<'_>, _: &str) -> ResultOf<Images> {
    let mut pages = vec![];
    for item in array(selected.index()?)? {
        pages.push(asset(required(item)?)?);
    }
    Ok(Images::Direct(pages))
}
