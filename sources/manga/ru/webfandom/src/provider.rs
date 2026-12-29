use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("По популярности", "views"),
        ("По дате", "date_publication"),
        ("По количеству глав", "chapters_count"),
    ],
};
const DIR: Select<'static> = Select {
    id: "dir",
    label: "Порядок",
    options: &[("По убыванию", "desc"), ("По возрастанию", "asc")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIR.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанры".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Тэги".into(),
        },
        FilterDef::Text {
            id: "categories_manga".into(),
            label: "Категории".into(),
        },
        FilterDef::Text {
            id: "publication_status".into(),
            label: "Статус".into(),
        },
    ]
}

const STATUS: &[(&str, &str)] = &[
    ("Закончен", "FINISHED"),
    ("Продолжается", "CONTINUES"),
    ("Заморожен", "FROZEN"),
    ("Нет переводчика", "NOT_TRANSLATOR"),
    ("Анонс", "ANNOUNCE"),
    ("Лицензировано", "LICENSED"),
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

const API: &str = "https://webfandom.ru/api/v1/catalog";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "publications/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/publications/")) {
        let path = format!(
            "publications/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut params = vec![];
    let mut order = if mode == "latest" {
        "-date_publication".to_string()
    } else {
        "-views".to_string()
    };
    if !q.is_empty() {
        params.push(format!("search={}", encode(q)));
    } else if !matches!(mode, "latest" | "popular") {
        for key in ["genres", "tags", "categories_manga"] {
            let terms = filter_text(filters, key);
            if terms.is_empty() {
                continue;
            }
            let data = xhr_json(&format!("{API}/{key}/list/?limit=100000"))?;
            let options = array(&data["results"])?;
            let mut values = vec![];
            for term in terms.split(',').map(str::trim) {
                let item = options
                    .iter()
                    .find(|row| row["slug"] == term || row["name"] == term)
                    .ok_or(UNSUPPORTED)?;
                values.push(required(&item["slug"])?);
            }
            params.push(format!("{key}={}", encode(&values.join(","))));
        }
        let statuses = codes(filter_text(filters, "publication_status"), STATUS)?;
        if !statuses.is_empty() {
            params.push(format!(
                "publication_status={}",
                encode(&statuses.join(","))
            ));
        }
        let sign = if DIR.selected(filters)? == Some("asc") {
            ""
        } else {
            "-"
        };
        order = format!("{sign}{}", SORT.selected(filters)?.unwrap_or("views"));
    }
    params.push("limit=40".into());
    if n > 1 {
        params.push(format!("offset={}", u64::from(n - 1) * 40));
    }
    params.push(format!("type=MANGA&sort={order}"));
    let data = xhr_json(&format!("{API}/publications/?{}", params.join("&")))?;
    let mut books = vec![];
    for row in array(&data["results"])? {
        let path = format!("publications/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(&path, required(&row["name"])?, row["image"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) * 40 < data["count"].as_u64().ok_or(BAD)?,
    })
}

fn detail(path: &str) -> ResultOf<Value> {
    let row = xhr_json(&format!("{API}/{}/", path.trim_end_matches('/')))?;
    if row["slug"]
        != path
            .trim_end_matches('/')
            .strip_prefix("publications/")
            .ok_or(DENIED)?
    {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = detail(path)?;
    let names = |key: &str| -> Vec<String> {
        row[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["name"].as_str().map(str::to_owned))
            .collect()
    };
    let authors = names("authors");
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        cover_url: cover(row["image"].as_str()),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        genres: names("genres"),
        status: row["publication_status"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let row = detail(path)?;
    if required(&row["publication_status"])? == "LICENSED" {
        return Err(DENIED.into());
    }
    let data = xhr_json(&format!(
        "{API}/{}/chapters/?ordering=desc&limit=100000",
        path.trim_end_matches('/')
    ))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for entry in array(&data["results"])? {
        let id = required(&entry["slug"])?;
        work_path(id, "")?;
        let volume = entry["volume"].as_i64().ok_or(BAD)?;
        let number = entry["chapter"].as_f64().ok_or(BAD)?;
        dates.push(entry["date_create"].as_str().unwrap_or_default().to_owned());
        chapters.push(chapter(
            path,
            id,
            &format!("Том {volume} Глава {number}"),
            Some(number as f32),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    let publication = Publication {
        title: row["name"].as_str().map(str::to_owned),
        ..Publication::default()
    };
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let row = xhr_json(&format!("{API}/publication_chapters/{id}/"))?;
    if row.get("slug").is_some_and(|v| v != id) || row["publication_status"] == "LICENSED" {
        return Err(DENIED.into());
    }
    let mut pages = vec![];
    for item in array(&row["content"])? {
        pages.push((
            item["number"].as_u64().ok_or(BAD)?,
            image(SITE, required(&item["image"])?)?,
        ));
    }
    pages.sort_by_key(|item| item.0);
    if pages.windows(2).any(|items| items[0].0 == items[1].0) {
        return Err(BAD.into());
    }
    Ok(Images::Direct(
        pages.into_iter().map(|item| item.1).collect(),
    ))
}
