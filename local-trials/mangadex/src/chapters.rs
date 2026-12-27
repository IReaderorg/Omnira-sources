use super::*;

pub(super) fn feed(id: &str, lang: &str, page: u32) -> Result<ChapterPage, String> {
    let start = offset(page, 100)?;
    let response = request(&format!(
        "/manga/{id}/feed?limit=100&offset={start}&translatedLanguage%5B%5D={lang}&contentRating%5B%5D=safe&order%5Bvolume%5D=asc&order%5Bchapter%5D=asc&includeExternalUrl=0&includes%5B%5D=scanlation_group"
    ))?;
    let (rows, has_next_page) = collection(&response, start, 100)?;
    let mut chapters = Vec::new();
    for row in rows {
        if let Some(item) = chapter(row, id, lang)? {
            chapters.push(item);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

pub(super) fn chapter(row: &Value, book: &str, lang: &str) -> Result<Option<ChapterItem>, String> {
    let id = row["id"].as_str().filter(|s| uuid(s)).ok_or(INVALID)?;
    let attrs = &row["attributes"];
    let relations = row["relationships"].as_array().ok_or(INVALID)?;
    if row["type"] != "chapter"
        || attrs["translatedLanguage"] != lang
        || !relations
            .iter()
            .any(|r| r["type"] == "manga" && r["id"] == book)
    {
        return Err(INVALID.into());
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
    Ok(page_urls(value, UPLOADS)?
        .into_iter()
        .map(|url| ChapterPageContent::ImageUrl { url, alt: None })
        .collect())
}

pub(super) fn page_urls(value: &Value, origin: &str) -> Result<Vec<String>, String> {
    let chapter = &value["chapter"];
    let hash = chapter["hash"]
        .as_str()
        .filter(|h| h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(INVALID)?;
    let data = chapter["data"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 512)
        .ok_or(INVALID)?;
    data.iter()
        .map(|item| {
            let file = item.as_str().filter(|f| filename(f)).ok_or(INVALID)?;
            Ok(format!("{origin}/data/{hash}/{file}"))
        })
        .collect()
}
