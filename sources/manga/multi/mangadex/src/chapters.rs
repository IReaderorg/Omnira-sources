use super::*;

// ABI 1 chapter assembly stores at most 128 images. The online illustrated
// reader instead receives bounded descriptors for the selected chapter.
const MAX_LEGACY_IMAGES: usize = 128;
pub(super) const MAX_PAGE_DESCRIPTORS: u64 = 512;

pub(super) fn lookup(id: &str) -> Result<Value, String> {
    if !uuid(id) {
        return Err(DENIED.into());
    }
    let mut reply = request(&format!(
        "/chapter/{id}?includes%5B%5D=manga&includes%5B%5D=scanlation_group"
    ))?;
    if reply["data"]["id"] != id {
        return Err("source.stale".into());
    }
    Ok(reply["data"].take())
}

pub(super) fn parent(row: &Value) -> Result<(&str, &str), String> {
    let mut parents = row["relationships"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .filter(|r| r["type"] == "manga");
    let parent = parents.next().ok_or(INVALID)?;
    if parents.next().is_some() || parent["attributes"]["contentRating"] != "safe" {
        return Err(DENIED.into());
    }
    let book = parent["id"].as_str().filter(|s| uuid(s)).ok_or(INVALID)?;
    let lang = row["attributes"]["translatedLanguage"]
        .as_str()
        .filter(|s| LANGUAGES.contains(s))
        .ok_or(DENIED)?;
    Ok((book, lang))
}

pub(super) fn feed(
    id: &str,
    lang: &str,
    page: u32,
    limit: u32,
    illustrated: bool,
) -> Result<(ChapterPage, usize), String> {
    let start = offset(page, limit)?;
    let language = if lang == ALL {
        String::new()
    } else {
        format!("&translatedLanguage%5B%5D={lang}")
    };
    let response = request(&format!(
        "/manga/{id}/feed?limit={limit}&offset={start}{language}&contentRating%5B%5D=safe&order%5Bvolume%5D=asc&order%5Bchapter%5D=asc&includeExternalUrl=0&includeUnavailable=0&includeFuturePublishAt=0&includes%5B%5D=scanlation_group"
    ))?;
    let (rows, has_next_page) = collection(&response, start, limit)?;
    let mut chapters = Vec::new();
    for row in rows {
        let actual = if lang == ALL {
            let code = row["attributes"]["translatedLanguage"]
                .as_str()
                .ok_or(INVALID)?;
            if !LANGUAGES.contains(&code) {
                continue;
            }
            code
        } else {
            lang
        };
        if let Some(mut item) = chapter(row, id, actual)? {
            if lang == ALL {
                item.title = format!("[{actual}] {}", item.title);
                // The legacy reader retains its canonical chapter URL. The
                // illustrated reader also pins the translation on selection.
                if illustrated {
                    item.key.push('/');
                    item.key.push_str(actual);
                }
            }
            chapters.push(item);
        }
    }
    Ok((
        ChapterPage {
            chapters,
            has_next_page,
        },
        rows.len(),
    ))
}

pub(super) fn chapter(row: &Value, book: &str, lang: &str) -> Result<Option<ChapterItem>, String> {
    let id = row["id"].as_str().filter(|s| uuid(s)).ok_or(INVALID)?;
    let attrs = &row["attributes"];
    let relations = row["relationships"].as_array().ok_or(INVALID)?;
    let mut parents = relations.iter().filter(|r| r["type"] == "manga");
    if row["type"] != "chapter"
        || attrs["translatedLanguage"] != lang
        || parents.next().is_none_or(|r| r["id"] != book)
        || parents.next().is_some()
    {
        return Err(INVALID.into());
    }
    // A chapter may have been withdrawn since the catalog was displayed.
    // Older responses omit isUnavailable altogether.
    if let Some(flag) = attrs.get("isUnavailable")
        && flag.as_bool().ok_or(INVALID)?
    {
        return Ok(None);
    }
    if !attrs["externalUrl"].is_null() || attrs["pages"].as_u64().ok_or(INVALID)? == 0 {
        return Ok(None);
    }
    let mut labels = Vec::new();
    for (field, prefix) in [("volume", "Vol. "), ("chapter", "Ch. "), ("title", "")] {
        if let Some(text) = attrs[field]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            labels.push(format!("{prefix}{text}"));
        }
    }
    if labels.is_empty() {
        labels.push("One-shot".into());
    }
    let groups = relations
        .iter()
        .filter(|r| r["type"] == "scanlation_group")
        .map(|r| {
            r["attributes"]["name"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or(INVALID)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !groups.is_empty() {
        labels.push(groups.join(", "));
    }
    Ok(Some(ChapterItem {
        key: format!("{SITE}/chapter/{id}"),
        title: labels.join(" · "),
        number: attrs["chapter"]
            .as_str()
            .and_then(|n| n.parse::<f32>().ok())
            .filter(|n| n.is_finite()),
        date_upload: None,
    }))
}

pub(super) fn at_home(id: &str) -> Result<Value, String> {
    request(&format!("/at-home/server/{id}?forcePort443=true"))
}

pub(super) fn images(value: &Value) -> Result<Vec<ChapterPageContent>, String> {
    // An at-home response never grants a new image origin. Do not rewrite
    // assigned hosts or keep expiring routes as durable chapter identities.
    if value["baseUrl"] != UPLOADS {
        return Err(DENIED.into());
    }
    Ok(page_urls(value, UPLOADS, None)?
        .into_iter()
        .map(|url| ChapterPageContent::ImageUrl { url, alt: None })
        .collect())
}

pub(super) fn page_urls(
    value: &Value,
    origin: &str,
    expected: Option<u64>,
) -> Result<Vec<String>, String> {
    let chapter = &value["chapter"];
    let hash = chapter["hash"]
        .as_str()
        .filter(|h| h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(INVALID)?;
    let data = chapter["data"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or(INVALID)?;
    match expected {
        None if data.len() > MAX_LEGACY_IMAGES => return Err("source.limit".into()),
        Some(n) if n > MAX_PAGE_DESCRIPTORS => return Err(INVALID.into()),
        Some(n) if n != data.len() as u64 => return Err("source.stale".into()),
        _ => {}
    }
    data.iter()
        .map(|item| {
            let file = item.as_str().filter(|f| filename(f)).ok_or(INVALID)?;
            Ok(format!("{origin}/data/{hash}/{file}"))
        })
        .collect()
}
