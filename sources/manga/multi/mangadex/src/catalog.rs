use super::*;
use omnira_source_sdk::templates::catalog::Select;

// Keiyoushi src/all/mangadex Filters.kt (Apache-2.0). These are provider
// tag IDs, not the user's translated display titles or the saved edition.
pub(super) const FORMAT: Select<'static> = Select {
    id: "format",
    label: "Format",
    options: &[
        ("All", ""),
        ("Long strip", "3e2b8dae-350e-4ab8-a8ce-016e844b9f0d"),
        ("Full color", "f5ba408b-0e7a-484d-8d49-4e9125ac96de"),
        ("One-shot", "0234a31e-a729-4e28-9d6a-3f87c4966b9e"),
        ("Web comic", "e197df38-d0e7-43b5-9b09-2842d0c326dd"),
        ("Anthology", "51d83883-4103-437c-b4b1-731cb73d786c"),
        ("Four-panel", "b11fda93-8f1d-4bef-b2ed-8803d3733170"),
    ],
};
pub(super) const AUDIENCE: Select<'static> = Select {
    id: "demographic",
    label: "Publication demographic",
    options: &[
        ("All", ""),
        ("Shounen", "shounen"),
        ("Shoujo", "shoujo"),
        ("Seinen", "seinen"),
        ("Josei", "josei"),
        ("Unspecified", "none"),
    ],
};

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

// Convert a known public MangaDex link into a selector. Never request the
// pasted URL, forward its query string or pass an unknown URL to title search.
pub(super) fn search(text: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
    let mut query = query(page, filters)?;
    let selector;
    let term = if let Some(rest) = text.strip_prefix("https://mangadex.org/") {
        let (path, edition) = match rest.split_once('?') {
            Some((path, lang)) => (path, Some(lang.strip_prefix("lang=").ok_or(DENIED)?)),
            None => (rest, None),
        };
        let mut pieces = path.split('/');
        let kind = pieces.next().ok_or(DENIED)?;
        let id = pieces.next().filter(|s| uuid(s)).ok_or(DENIED)?;
        let tail = pieces.next().unwrap_or_default();
        if pieces.next().is_some()
            || tail == "."
            || tail == ".."
            || !tail
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(DENIED.into());
        }
        let prefix = match kind {
            "title" | "manga" => "id",
            "chapter" if tail.bytes().all(|b| b.is_ascii_digit()) => "ch",
            "group" => "grp",
            "author" => "author",
            _ => return Err(DENIED.into()),
        };
        // A normalized saved title link uses /<language>. Do not treat that
        // suffix as a public title slug and silently search in English.
        let saved = (kind == "title" && edition_code(tail)).then_some(tail);
        if saved.is_some() && edition.is_some() && saved != edition {
            return Err(DENIED.into());
        }
        if let Some(lang) = edition.or(saved) {
            if prefix != "id" || !edition_code(lang) {
                return Err(DENIED.into());
            }
            return edition_page(page, filters, query, id, lang);
        }
        selector = format!("{prefix}:{id}");
        &selector
    } else {
        if text.contains("://") || text.starts_with("//") {
            return Err(DENIED.into());
        }
        text
    };
    if let Some(id) = term.strip_prefix("ch:") {
        if !uuid(id) {
            return Err("source.unsupported".into());
        }
        if page != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let row = chapters::lookup(id)?;
        let (book, lang) = chapters::parent(&row)?;
        if chapters::chapter(&row, book, lang)?.is_none() {
            return Err("source.unavailable".into());
        }
        let edition = if query.lang == ALL { ALL } else { lang };
        return edition_page(page, filters, query, book, edition);
    }
    query.path.push('&');
    query.path.push_str(&search_suffix(term, filters)?);
    fetch(query, term.strip_prefix("id:"))
}

fn edition_page(
    page: u32,
    filters: &[FilterValue],
    current: Query<'_>,
    id: &str,
    lang: &str,
) -> Result<BookPage, String> {
    let mut selected;
    let mut request = if current.lang == lang {
        current
    } else {
        if filters.iter().any(|f| f.id == "language") {
            return Err("source.unsupported".into());
        }
        selected = filters.to_vec();
        selected.push(FilterValue {
            id: "language".into(),
            value: lang.into(),
        });
        query(page, &selected)?
    };
    request.path.push_str(&format!("&ids%5B%5D={id}"));
    fetch(request, Some(id))
}

// Match MangaDex's ID searches without treating arbitrary input as a URL.
pub(super) fn search_suffix(query: &str, filters: &[FilterValue]) -> Result<String, String> {
    for (prefix, field) in [
        ("grp:", "group"),
        ("author:", "authorOrArtist"),
        ("id:", "ids%5B%5D"),
    ] {
        if let Some(id) = query.strip_prefix(prefix) {
            if !uuid(id)
                || (field == "group"
                    && filters
                        .iter()
                        .any(|f| f.id == "group" && !f.value.is_empty()))
            {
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
            "language" if language.is_none() && edition_code(value) => language = Some(value),
            "original" if original.is_none() => {
                let (_, codes) = ORIGINALS
                    .iter()
                    .find(|(name, _)| *name == value)
                    .ok_or("source.unsupported")?;
                original = Some(*codes);
            }
            "status" if status.is_none() && STATUS.contains(&value) => status = Some(value),
            "group" if group.is_none() && (value.is_empty() || uuid(value)) => group = Some(value),
            "format" | "demographic" => {}
            "available" if available.is_none() && matches!(value, "true" | "false") => {
                available = Some(value == "true")
            }
            _ => return Err("source.unsupported".into()),
        }
    }
    let lang = language.unwrap_or("en");
    let mut path = format!("/manga?limit={PAGE_SIZE}&offset={start}");
    if lang != ALL {
        path.push_str(&format!("&availableTranslatedLanguage%5B%5D={lang}"));
    }
    path.push_str(&format!("&contentRating%5B%5D=safe&{INCLUDES}"));
    if let Some(s) = status.filter(|s| *s != "all") {
        path.push_str(&format!("&status%5B%5D={s}"));
    }
    let codes = original.unwrap_or_default();
    for code in codes {
        path.push_str("&originalLanguage%5B%5D=");
        path.push_str(code);
    }
    if let Some(id) = group.filter(|s| !s.is_empty()) {
        path.push_str("&group=");
        path.push_str(id);
    }
    if available == Some(true) {
        path.push_str("&hasAvailableChapters=true");
    }
    for (field, value) in [
        ("includedTags", FORMAT.selected(filters)?),
        ("publicationDemographic", AUDIENCE.selected(filters)?),
    ] {
        if let Some(v) = value.filter(|s| !s.is_empty()) {
            path.push_str(&format!("&{field}%5B%5D={v}"));
        }
    }
    Ok(Query {
        start,
        path,
        lang,
        originals: codes,
    })
}

pub(super) fn list(page: u32, filters: &[FilterValue], suffix: &str) -> Result<BookPage, String> {
    let mut query = query(page, filters)?;
    query.path.push('&');
    query.path.push_str(suffix);
    fetch(query, None)
}

fn fetch(query: Query<'_>, expected: Option<&str>) -> Result<BookPage, String> {
    let Query {
        start,
        path,
        lang,
        originals,
    } = query;
    let response = request(&path)?;
    let (rows, has_next_page) = collection(&response, start, PAGE_SIZE)?;
    if let Some(id) = expected
        && (has_next_page || rows.len() > 1 || rows.first().is_some_and(|row| row["id"] != id))
    {
        return Err("source.stale".into());
    }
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
