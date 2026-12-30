//! Atsumaru.kt:46–165. The source keeps the safer public browse defaults.
use super::{cdn, public, token};
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

const LIMIT_PER_PAGE: u32 = 40;

pub fn filters() -> Vec<FilterDef> {
    [
        (
            "type",
            "Comic type",
            &["All", "Manga", "Manhwa", "Manhua", "OEL"][..],
        ),
        ("translation", "Translation", &["All", "Official"][..]),
        (
            "sort",
            "Sort",
            &[
                "Popularity",
                "Trending",
                "Recently added",
                "Top rated",
                "Title",
            ][..],
        ),
    ]
    .into_iter()
    .map(|(key, title, values)| FilterDef::Select {
        id: key.into(),
        label: title.into(),
        options: values.iter().map(|s| (*s).to_owned()).collect(),
    })
    .collect()
}

fn browse(mode: &str, page: u32, types: &str) -> ResultOf<String> {
    let path = match mode {
        "popular" => "popular",
        "latest" => "recentlyUpdated",
        _ => return Err(UNSUPPORTED.into()),
    };
    let types = match types {
        "" | "All" => "Manga,Manwha,Manhua,OEL",
        "Manhwa" => "Manwha",
        s => s,
    };
    let offset = (page - 1) * LIMIT_PER_PAGE;
    let suffix = if mode == "popular" {
        "&timeframe=daily"
    } else {
        ""
    };
    Ok(format!(
        "{SITE}/api/home2/{path}?offset={offset}&limit={LIMIT_PER_PAGE}&types={}&mediums=Comic{suffix}",
        encode(types)
    ))
}

fn search(query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<String> {
    let mut conditions = vec![];
    let mut query_params = vec![
        ("q", if query.is_empty() { "*" } else { query }),
        ("query_by", "title,englishTitle,otherNames,authors,acronyms"),
        ("query_by_weights", "4,3,2,2,1"),
        ("num_typos", "4,3,2,1,0"),
        ("prefix", "true,true,true,true,false"),
        ("include_fields", "id,title,posterMedium"),
    ];
    let types = filter_text(filters, "type");
    match types {
        "" | "All" => {}
        "Manhwa" => conditions.push("type:=[`Manhwa`,`Manwha`]".to_owned()),
        "Manga" | "Manhua" | "OEL" => conditions.push(format!("type:=[`{types}`]")),
        _ => return Err(UNSUPPORTED.into()),
    }
    conditions.push("medium:!=[`Novel`]".into());
    conditions.push("isAdult:=false".into());
    if query.is_empty() {
        conditions.push("mbContentRating:!=[`Pornographic`]".into());
    }
    if filter_text(filters, "translation") == "Official" {
        conditions.push("officialTranslation:=true".into());
    }
    let sort = match filter_text(filters, "sort") {
        "" | "Popularity" => {
            conditions.push("views:>0".into());
            "views:desc"
        }
        "Top rated" => {
            conditions.push("mbRating:>0".into());
            "mbRating:desc"
        }
        "Title" => "title:asc",
        "Trending" => "trending:desc",
        "Recently added" => "dateAdded:desc",
        _ => return Err(UNSUPPORTED.into()),
    };
    conditions.push("hidden:!=true".into());
    let criteria = conditions.join(" && ");
    let page = page.to_string();
    let limit = LIMIT_PER_PAGE.to_string();
    query_params.extend([
        ("filter_by", criteria.as_str()),
        ("page", &page),
        ("per_page", &limit),
    ]);
    query_params.push(if query.is_empty() {
        ("sort_by", sort)
    } else {
        ("infix", "off,off,fallback,off,off")
    });
    let params = query_params
        .into_iter()
        .map(|(name, value)| format!("{name}={}", encode(value)))
        .collect::<Vec<_>>()
        .join("&");
    Ok(format!(
        "{SITE}/collections/manga/documents/search?{params}"
    ))
}

pub fn catalog(mode: &str, query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let searching = mode == "search";
    let endpoint = if searching {
        search(query, page, filters)?
    } else {
        if filter_text(filters, "translation") == "Official"
            || !matches!(filter_text(filters, "sort"), "" | "Popularity")
        {
            return Err(UNSUPPORTED.into());
        }
        browse(mode, page, filter_text(filters, "type"))?
    };
    let data = xhr_json(&endpoint)?;
    let rows = array(&data[if searching { "hits" } else { "items" }])?;
    if rows.len() > LIMIT_PER_PAGE as usize {
        return Err(LIMIT.into());
    }
    let has_next_page = if searching {
        if data["page"].as_u64() != Some(u64::from(page))
            || data["request_params"]["per_page"].as_u64() != Some(u64::from(LIMIT_PER_PAGE))
        {
            return Err(BAD.into());
        }
        u64::from(page * LIMIT_PER_PAGE) < data["found"].as_u64().ok_or(BAD)?
    } else {
        rows.len() == LIMIT_PER_PAGE as usize
    };
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for row in rows {
        let work = if searching { &row["document"] } else { row };
        if !public(work) {
            continue;
        }
        let id = token(required(&work["id"])?)?;
        if !seen.insert(id) {
            continue;
        }
        let art = work["largeImage"]
            .as_str()
            .or_else(|| work["posterMedium"].as_str())
            .and_then(|s| cdn(s).ok());
        books.push(book(
            &format!("manga/{id}"),
            required(&work["title"])?,
            art.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}
