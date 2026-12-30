//! Public Strapi catalog from KappaBeast.kt:32–138. See NOTICE.
use crate::{ORIGINS, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

const MEDIA: [(&str, &str); 2] = [
    ("populate[media][populate]", "*"),
    ("populate[category][fields][0]", "name"),
];

fn data(kind: &str, params: &[(&str, &str)]) -> ResultOf<Value> {
    let query = params
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect::<Vec<_>>()
        .join("&");
    xhr_json(&format!("{}/api/{kind}?{query}", ORIGINS[1]))
}

fn token(s: &str) -> ResultOf<&str> {
    if s.is_empty()
        || s.len() > 96
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(DENIED.into());
    }
    Ok(s)
}

fn slug(work: &str) -> ResultOf<&str> {
    token(work.strip_prefix("series/").ok_or(DENIED)?)
}

pub fn validate(work: &str) -> ResultOf<()> {
    slug(work).map(|_| ())
}

pub fn filters() -> Vec<FilterDef> {
    [
        (
            "genre",
            "Genre",
            &[
                "All",
                "Fantasy",
                "Romance",
                "Comedy",
                "Drama",
                "Thriller",
                "Action",
                "Psychological",
                "Isekai",
            ][..],
        ),
        (
            "status",
            "Status",
            &["All", "Ongoing", "Completed", "Hiatus"][..],
        ),
        ("type", "Type", &["All", "Manga", "Manhwa", "Manhua"][..]),
        (
            "sort",
            "Sort",
            &["Popularity", "Latest Updates", "Newest", "A-Z Name"][..],
        ),
    ]
    .into_iter()
    .map(|(id, label, options)| FilterDef::Select {
        id: id.into(),
        label: label.into(),
        options: options.iter().map(|v| (*v).to_owned()).collect(),
    })
    .collect()
}

fn poster(row: &Value) -> Option<String> {
    let file = row["media"][0]["coverImage"]["url"].as_str()?;
    if !file.starts_with("/uploads/") || file.contains(['?', '#']) {
        return None;
    }
    cover(Some(&format!("{}{file}", ORIGINS[1])))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let select = |key| {
        let value = filter_text(filters, key);
        if value == "All" { "" } else { value }
    };
    let sort = match (mode, select("sort")) {
        ("latest", _) | (_, "Latest Updates") => "updatedAt:desc",
        (_, "Newest") => "createdAt:desc",
        (_, "A-Z Name") => "title:asc",
        _ => "",
    };
    let result = data(
        "mangas",
        &[
            ("filters[title][$containsi]", q),
            ("pagination[page]", &n.to_string()),
            ("pagination[pageSize]", "20"),
            MEDIA[0],
            MEDIA[1],
            ("filters[category][name][$eq]", select("genre")),
            ("filters[manga_status][$eq]", select("status")),
            ("filters[type][$eq]", select("type")),
            ("sort[0]", sort),
        ],
    )?;
    let page = &result["meta"]["pagination"];
    let total = page["pageCount"].as_u64().ok_or(BAD)?;
    let rows = array(&result["data"])?;
    if page["page"].as_u64() != Some(u64::from(n)) || rows.len() > 20 {
        return Err(BAD.into());
    }
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for row in rows {
        let slug = token(required(&row["slug"])?)?;
        if !seen.insert(slug) {
            return Err(BAD.into());
        }
        books.push(book(
            &format!("series/{slug}"),
            required(&row["title"])?,
            poster(row).as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) < total,
    })
}

fn one(mut data: Value) -> ResultOf<Value> {
    let rows = array(&data["data"])?;
    match rows {
        [] => Err("source.removed".into()),
        [_] => Ok(data["data"][0].take()),
        _ => Err(BAD.into()),
    }
}

fn fetch_work(work: &str) -> ResultOf<Value> {
    let slug = slug(work)?;
    let row = one(data(
        "mangas",
        &[
            ("filters[slug][$eq]", slug),
            MEDIA[0],
            MEDIA[1],
            ("populate[chapters][fields][0]", "number"),
            ("populate[chapters][fields][1]", "title"),
            ("populate[chapters][fields][2]", "createdAt"),
            ("populate[chapters][sort][0]", "number:desc"),
            ("pagination[pageSize]", "1"),
        ],
    )?)?;
    if row["slug"].as_str() != Some(slug) {
        return Err(DENIED.into());
    }
    token(required(&row["documentId"])?)?;
    Ok(row)
}

pub fn details(work: &str) -> ResultOf<BookDetails> {
    let row = fetch_work(work)?;
    let genres = match row["category"].as_array() {
        Some(categories) => categories
            .iter()
            .take(64)
            .map(|v| required(&v["name"]).map(str::to_owned))
            .collect::<ResultOf<_>>()?,
        None => vec![],
    };
    Ok(BookDetails {
        key: format!("{SITE}/{work}"),
        title: required(&row["title"])?.into(),
        author: row["author"].as_str().map(str::to_owned),
        cover_url: poster(&row),
        description: row["description"].as_str().map(str::to_owned),
        genres,
        status: row["manga_status"].as_str().map(str::to_owned),
    })
}

fn number(input: &Value) -> ResultOf<String> {
    let value = input
        .as_f64()
        .filter(|v| (0.0..=1_000_000.0).contains(v))
        .ok_or(BAD)?;
    let text = value.to_string();
    if text.len() > 24 {
        return Err(BAD.into());
    }
    Ok(text)
}

pub fn chapters(work: &str, n: u32) -> ResultOf<Index> {
    let row = fetch_work(work)?;
    let key = required(&row["documentId"])?;
    let mut chapters = vec![];
    if n == 1 && !row["chapters"].is_null() {
        for entry in array(&row["chapters"])? {
            let number = number(&entry["number"])?;
            let mut label = format!("Chapter {number}");
            if let Some(extra) = entry["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != label)
            {
                label.push_str(" - ");
                label.push_str(extra);
            }
            let mut item = chapter(
                work,
                &format!("{key}/{number}"),
                &label,
                number.parse().ok(),
            )?;
            item.date_upload = entry["createdAt"]
                .as_str()
                .and_then(mihon_illustrated::time::timestamp);
            chapters.push(item);
        }
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication: Publication::titled(required(&row["title"])?),
    })
}

pub fn images(_work: &str, id: &str) -> ResultOf<Images> {
    // Only the regional reader's freshly rechecked document and chapter pair
    // reaches this function. Chapter numbers are not globally unique.
    let (document, serial) = id.split_once('/').ok_or(DENIED)?;
    let record = one(data(
        "chapters",
        &[
            ("filters[manga][documentId][$eq]", token(document)?),
            ("filters[number][$eq]", serial),
            ("pagination[pageSize]", "1"),
        ],
    )?)?;
    if record
        .get("number")
        .is_some_and(|n| number(n).as_deref() != Ok(serial))
        || record["manga"]
            .get("documentId")
            .is_some_and(|d| d.as_str() != Some(document))
    {
        return Err(DENIED.into());
    }
    let doc = Node::parse(required(&record["htmlContent"])?)?;
    let mut urls = vec![];
    for link in doc.select("div.separator > a")? {
        let raw = link.attr("href").ok_or(BAD)?;
        if raw.contains(['?', '#', '\\']) || raw.contains('%') || raw.starts_with("//") {
            return Err(DENIED.into());
        }
        // Keep the supplied resource. Do not synthesize an unadvertised size
        // or turn an external asset into a grant. The SDK requests review.
        urls.push(image(SITE, &raw)?);
    }
    if urls.is_empty() || urls.len() > 1024 {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}
