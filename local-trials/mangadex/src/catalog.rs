use super::*;

fn localized(value: &Value, lang: &str) -> Option<String> {
    let map = value.as_object()?;
    map.get(lang)
        .into_iter()
        .chain(map.get("en"))
        .chain(map.values())
        .filter_map(Value::as_str)
        .map(str::trim)
        .find(|s| !s.is_empty())
        .map(str::to_owned)
}

pub(super) fn details(row: &Value, lang: &str) -> Result<BookDetails, String> {
    let id = row["id"].as_str().filter(|s| uuid(s)).ok_or(INVALID)?;
    let attrs = &row["attributes"];
    if row["type"] != "manga" || attrs["contentRating"] != "safe" {
        return Err(DENIED.into());
    }
    let title = attrs["title"][lang]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            attrs["altTitles"]
                .as_array()?
                .iter()
                .filter_map(|a| a[lang].as_str())
                .find(|s| !s.trim().is_empty())
        })
        .map(str::to_owned)
        .or_else(|| localized(&attrs["title"], lang))
        .ok_or(INVALID)?;
    let rel = row["relationships"].as_array().ok_or(INVALID)?;
    let author = rel
        .iter()
        .filter(|r| r["type"] == "author")
        .filter_map(|r| r["attributes"]["name"].as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let cover_url = rel
        .iter()
        .find(|r| r["type"] == "cover_art")
        .and_then(|r| r["attributes"]["fileName"].as_str())
        .filter(|f| filename(f))
        .map(|file| format!("{UPLOADS}/covers/{id}/{file}.256.jpg"));
    Ok(BookDetails {
        key: format!("{SITE}/title/{id}?lang={lang}"),
        title,
        author: (!author.is_empty()).then_some(author),
        cover_url,
        description: localized(&attrs["description"], lang),
        status: attrs["status"].as_str().map(str::to_owned),
        genres: attrs["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| localized(&t["attributes"]["name"], lang))
            .collect(),
    })
}

const PAGE_SIZE: u32 = 20;

// Match MangaDex's ID searches without treating arbitrary input as a URL.
pub(super) fn search_suffix(query: &str, filters: &[FilterValue]) -> Result<String, String> {
    for (prefix, field) in [
        ("grp:", "group"),
        ("author:", "authorOrArtist"),
        ("id:", "ids%5B%5D"),
    ] {
        if let Some(id) = query.strip_prefix(prefix) {
            if !uuid(id) || (field == "group" && filters.iter().any(|f| f.id == "group")) {
                return Err("source.unsupported".into());
            }
            return Ok(format!("{field}={id}"));
        }
    }
    Ok(format!("title={}", encode_query_component(query)))
}

pub(super) fn has_more(start: u32, more: bool) -> bool {
    more && start < RESULT_WINDOW - PAGE_SIZE
}

pub(super) struct Query<'a> {
    pub(super) start: u32,
    pub(super) path: String,
    pub(super) lang: &'a str,
    pub(super) originals: &'static [&'static str],
}

pub(super) fn query(page: u32, filters: &[FilterValue]) -> Result<Query<'_>, String> {
    let start = offset(page, PAGE_SIZE)?;
    let mut original = None;
    let mut language = None;
    let mut status = None;
    let mut group = None;
    let mut available = None;
    for filter in filters {
        let value = filter.value.as_str();
        match filter.id.as_str() {
            "language" if language.is_none() && LANGUAGES.contains(&value) => {
                language = Some(value)
            }
            "original" if original.is_none() => {
                let (_, codes) = ORIGINALS
                    .iter()
                    .find(|(name, _)| *name == value)
                    .ok_or("source.unsupported")?;
                original = Some(*codes);
            }
            "status" if status.is_none() && STATUS.contains(&value) => status = Some(value),
            "group" if group.is_none() && uuid(value) => group = Some(value),
            "available" if available.is_none() && matches!(value, "true" | "false") => {
                available = Some(value == "true")
            }
            _ => return Err("source.unsupported".into()),
        }
    }
    let lang = language.unwrap_or("en");
    let mut path = format!(
        "/manga?limit={PAGE_SIZE}&offset={start}&availableTranslatedLanguage%5B%5D={lang}&contentRating%5B%5D=safe&{INCLUDES}"
    );
    if let Some(s) = status.filter(|s| *s != "all") {
        path.push_str(&format!("&status%5B%5D={s}"));
    }
    let codes = original.unwrap_or_default();
    for code in codes {
        path.push_str("&originalLanguage%5B%5D=");
        path.push_str(code);
    }
    if let Some(id) = group {
        path.push_str("&group=");
        path.push_str(id);
    }
    if available == Some(true) {
        path.push_str("&hasAvailableChapters=true");
    }
    Ok(Query {
        start,
        path,
        lang,
        originals: codes,
    })
}

pub(super) fn list(page: u32, filters: &[FilterValue], suffix: &str) -> Result<BookPage, String> {
    let Query {
        start,
        path,
        lang,
        originals,
    } = query(page, filters)?;
    let response = request(&format!("{path}&{suffix}"))?;
    let (rows, has_next_page) = collection(&response, start, PAGE_SIZE)?;
    let books = rows
        .iter()
        .map(|row| {
            if !originals.is_empty()
                && !row["attributes"]["originalLanguage"]
                    .as_str()
                    .is_some_and(|code| originals.contains(&code))
            {
                return Err(INVALID.to_owned());
            }
            let book = details(row, lang)?;
            Ok(BookItem {
                key: book.key,
                title: book.title,
                author: book.author,
                cover_url: book.cover_url,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(BookPage {
        books,
        has_next_page: has_more(start, has_next_page),
    })
}
