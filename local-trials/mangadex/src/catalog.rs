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

pub(super) fn list(page: u32, filters: &[FilterValue], suffix: &str) -> Result<BookPage, String> {
    let start = offset(page, 20)?;
    let mut language = None;
    let mut status = None;
    for filter in filters {
        let value = filter.value.as_str();
        match filter.id.as_str() {
            "language" if language.is_none() && LANGUAGES.contains(&value) => {
                language = Some(value)
            }
            "status" if status.is_none() && STATUS.contains(&value) => status = Some(value),
            _ => return Err("source.unsupported".into()),
        }
    }
    let lang = language.unwrap_or("en");
    let mut path = format!(
        "/manga?limit=20&offset={start}&availableTranslatedLanguage%5B%5D={lang}&contentRating%5B%5D=safe&{INCLUDES}"
    );
    if let Some(s) = status.filter(|s| *s != "all") {
        path.push_str(&format!("&status%5B%5D={s}"));
    }
    let response = request(&format!("{path}&{suffix}"))?;
    let (rows, has_next_page) = collection(&response, start, 20)?;
    let books = rows
        .iter()
        .map(|row| {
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
        has_next_page,
    })
}
