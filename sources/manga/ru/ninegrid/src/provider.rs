use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("По популярности", "popular"),
        ("По новизне", "latest"),
        ("По названию", "name"),
        ("По году", "year"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "publisher".into(),
            label: "Издатель".into(),
        },
        FilterDef::Text {
            id: "year".into(),
            label: "Год начала".into(),
        },
        FilterDef::Text {
            id: "genre".into(),
            label: "Жанры".into(),
        },
    ]
}

const GENRES: &[&str] = &[
    "Adult",
    "Crime",
    "Espionage",
    "Fantasy",
    "Historical",
    "Horror",
    "Humor",
    "Manga",
    "Martial Arts",
    "Math & Science",
    "Military",
    "Mystery",
    "Mythology",
    "Political",
    "Post-Apocalyptic",
    "Psychological",
    "Pulp",
    "Romance",
    "School Life",
    "Sci-Fi",
    "Slice of Life",
    "Spy",
    "Superhero",
    "Supernatural",
    "Thriller",
    "War",
    "Western",
];
const API: &str = "https://9grid.cc/api/external/v1";

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path).map(|_| ())
}

fn poster(id: &str) -> String {
    format!("{API}/series/{id}/thumbnail")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(result) = crate::links::linked(q, n, "", false)? {
        return Ok(result);
    }
    let mut url = format!("{API}/series?page={}&size=20", n.saturating_sub(1));
    if !matches!(mode, "popular" | "latest") {
        url.push_str(&format!("&q={}", encode(q)));
    }
    let sort = if mode == "latest" {
        "latest"
    } else {
        SORT.selected(filters)?.unwrap_or("popular")
    };
    url.push_str(&format!("&sort={sort}"));
    for key in ["publisher", "year"] {
        let value = filter_text(filters, key);
        if !value.is_empty() {
            url.push_str(&format!("&{key}={}", encode(value)));
        }
    }
    for term in filter_text(filters, "genre")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let name = GENRES
            .iter()
            .find(|s| s.eq_ignore_ascii_case(term))
            .ok_or(UNSUPPORTED)?;
        url.push_str(&format!("&genre={}", encode(name)));
    }
    let v = xhr_json(&url)?;
    let mut books = vec![];
    for item in array(&v["content"])? {
        let (Some(id), Ok(title)) = (item["id"].as_u64(), required(&item["name"])) else {
            continue;
        };
        let id = id.to_string();
        books.push(book(&id, title, Some(&poster(&id)))?);
    }
    let page = v["page"].as_u64().ok_or(BAD)?;
    Ok(BookPage {
        books,
        has_next_page: page.saturating_add(1) < v["totalPages"].as_u64().ok_or(BAD)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = xhr_json(&format!("{API}/series/{path}"))?;
    if row["id"].as_u64().ok_or(BAD)?.to_string() != path {
        return Err(DENIED.into());
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        cover_url: cover(Some(&poster(path))),
        author: row["publisherName"].as_str().map(str::to_owned),
        status: row["status"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let data = xhr_json(&format!("{API}/series/{path}/issues"))?;
    let mut chapters = vec![];
    let mut publication = Publication::default();
    let mut dates = vec![];
    for issue in array(&data["issues"])? {
        let label = required(&issue["number"])?;
        let lower = label.to_ascii_lowercase();
        let number = if let Some(s) = lower.strip_prefix("annual") {
            format!("1000.{}", s.trim_start()).parse().ok()
        } else {
            label.parse().ok()
        };
        let translations = array(&issue["translations"])?;
        for translation in translations {
            let id = required(&translation["id"])?;
            work_path(id, "")?;
            let mut title = format!("#{label}");
            if let Some(name) = issue["name"].as_str().filter(|s| !s.is_empty()) {
                title.push_str(&format!(" — {name}"));
            }
            let teams = translation["teamNames"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            if translations.len() > 1 && !teams.is_empty() {
                title.push_str(&format!(" [{teams}]"));
            }
            if chapters.len() >= 4096 {
                return Err(LIMIT.into());
            }
            let item = chapter(path, id, &title, number)?;
            dates.push(
                translation["createdAt"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            );
            publication.credit(&item, Some(&teams));
            chapters.push(item);
        }
    }
    upload_dates(&mut chapters, &dates);
    chapters.reverse();
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!("{API}/translations/{id}/pages"))?;
    let mut pages = vec![];
    for row in array(&data["pages"])? {
        pages.push((
            row["index"].as_u64().ok_or(BAD)?,
            image(SITE, required(&row["url"])?)?,
        ));
    }
    pages.sort_by_key(|p| p.0);
    Ok(Images::Direct(pages.into_iter().map(|p| p.1).collect()))
}
