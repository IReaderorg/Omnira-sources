use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TYPE: Select<'static> = Select {
    id: "type",
    label: "분류",
    options: &[("일본만화", ""), ("망가", "manga"), ("BL만화", "bl")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "연재 상태 (일본만화만)",
    options: &[("전체", ""), ("연재중", "ongoing"), ("완결", "completed")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "정렬",
    options: &[("업데이트", ""), ("조회", "views"), ("북마크", "bookmarks")],
};
const RANKING: Select<'static> = Select {
    id: "ranking",
    label: "랭킹",
    options: &[
        ("사용 안 함", ""),
        ("일간", "daily"),
        ("주간", "weekly"),
        ("월간", "monthly"),
        ("전체", "all"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        TYPE.definition(),
        STATUS.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "장르".into(),
        },
        RANKING.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "")
}

fn version() -> ResultOf<String> {
    let doc = document(&format!("{SITE}/"))?;
    let raw = attr(&doc, "#app", "data-page")?.ok_or(BAD)?;
    let data: Value = serde_json::from_str(&raw).map_err(|_| BAD)?;
    Ok(required(&data["version"])?.to_string())
}

fn browse(
    version: &str,
    q: &str,
    n: u32,
    mode: &str,
    filters: &[FilterValue],
) -> ResultOf<(Value, &'static str)> {
    let mut params = vec![];
    let filters = if mode == "search" { filters } else { &[] };
    let (path, group) = if !q.is_empty() {
        params.push(format!("q={}", encode(q)));
        ("search", "results")
    } else if let Some(period) = RANKING.selected(filters)?.filter(|s| !s.is_empty()) {
        return Ok((
            inertia(&format!("{SITE}/ranking?period={period}"), version)?,
            "items",
        ));
    } else {
        let path = TYPE.selected(filters)?.unwrap_or("");
        if path.is_empty()
            && let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty())
        {
            params.push(format!("status={status}"));
        }
        if mode == "popular" {
            params.push("sort=views".into());
        } else if let Some(sort) = SORT.selected(filters)?.filter(|s| !s.is_empty()) {
            params.push(format!("sort={sort}"));
        }
        let name = filter_text(filters, "genre");
        if !name.is_empty() {
            let options = inertia(&format!("{SITE}/"), version)?;
            let row = array(&options["genres"])?
                .iter()
                .find(|r| r["name"] == name)
                .ok_or(UNSUPPORTED)?;
            params.push(format!("genre={}", row["id"].as_u64().ok_or(BAD)?));
        }
        (path, "series")
    };
    if n > 1 {
        params.push(format!("page={n}"));
    }
    let mut url = format!("{SITE}/{path}");
    if !params.is_empty() {
        url.push('?');
        url.push_str(&params.join("&"));
    }
    Ok((inertia(&url, version)?, group))
}

fn art(row: &Value) -> Option<String> {
    omnira_source_sdk::host::utilities::join(SITE, row["coverUrl"].as_str()?).ok()
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let version = version()?;
    if let Some(path) = q.strip_prefix(&format!("{SITE}/")) {
        let route = local_path(path)?;
        let data = inertia(&format!("{SITE}/{route}"), &version)?;
        let slug = required(&data["series"]["slug"])?;
        validate(slug)?;
        return Ok(one_book(details(slug)?));
    }
    let (props, group) = browse(&version, q, n, mode, filters)?;
    let data = &props[group];
    let (rows, more) = if group == "items" {
        (data, false)
    } else {
        let now = data["currentPage"].as_u64().ok_or(BAD)?;
        (&data["data"], now < data["lastPage"].as_u64().ok_or(BAD)?)
    };
    let mut books = vec![];
    for row in array(rows)? {
        let slug = required(&row["slug"])?;
        validate(slug)?;
        books.push(book(slug, required(&row["title"])?, art(row).as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn series(path: &str, version: &str) -> ResultOf<Value> {
    let data = inertia(&format!("{SITE}/{path}"), version)?;
    if data["series"]["slug"] != path {
        return Err(BAD.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = series(path, &version()?)?;
    let row = &data["series"];
    let mut genres = vec![];
    for genre in array(&row["genres"])? {
        genres.push(required(genre)?.into());
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        cover_url: cover(art(row).as_deref()),
        author: None,
        genres,
        description: row["description"].as_str().map(str::to_owned),
        status: Some(
            if row["isCompleted"] == true {
                "Completed"
            } else {
                "Ongoing"
            }
            .into(),
        ),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut chapters = vec![];
    if n == 1 {
        let current = version()?;
        let data = series(path, &current)?;
        publication.title = data["series"]["title"].as_str().map(str::to_string);
        // Keep selection on the release that supplied this fresh index.
        publication.current_index = Some(Value::String(current));
        for row in array(&data["episodes"])? {
            let code = required(&row["code"])?;
            work_path(code, "")?;
            chapters.push(chapter(path, code, required(&row["title"])?, None)?);
        }
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(selected: &Selection<'_>, code: &str) -> ResultOf<Images> {
    let path: &str = selected;
    let base = format!("{SITE}/{path}/{code}");
    let props = inertia(&base, required(selected.index()?)?)?;
    let mut urls = vec![];
    for row in array(&props["images"])? {
        urls.push(omnira_source_sdk::host::utilities::join(
            &base,
            required(&row["url"])?,
        )?);
    }
    Ok(Images::Direct(urls))
}
