// SPDX-License-Identifier: Apache-2.0
// LuxManga and MangaDE return the requested resource ID in the payload.
// Check it before using a response to construct child keys or load images.
fn matching_id(row: Value, expected: &str) -> Reply<Value> {
    if id(&row["id"])? != expected {
        return Err(DENIED.into());
    }
    Ok(row)
}

fn lux_images(cid: &str) -> Reply<Value> {
    let mut row = matching_id(api(&format!("chapters/{cid}"))?, cid)?;
    // The price can change between the chapter list and the reader request.
    if !available(&row) {
        return Err(DENIED.into());
    }
    Ok(row["images"].take())
}

fn mangade_images(route: &str) -> Reply<Value> {
    let raw = route
        .strip_prefix("chapters/")
        .and_then(|s| s.strip_suffix("/view"))
        .ok_or(DENIED)?;
    let cid = segment(raw)?;
    let mut row = matching_id(api(route)?["data"].take(), cid)?;
    Ok(row["chapter_images"].take())
}

fn work_author(row: &Value) -> Option<String> {
    let author = scalar(&row["author"])?;
    if SLUG != "luxmanga" {
        return Some(author);
    }
    let name = author.trim();
    (!name.is_empty() && name != "n/a").then(|| name.replace(" / ", ", "))
}

fn normalized_status(status: Option<String>) -> Option<String> {
    match (SLUG, status.as_deref()) {
        ("luxmanga", Some("ongoing")) | ("mangade", Some("Releasing")) => Some("Ongoing".into()),
        ("luxmanga", Some("completed")) => Some("Completed".into()),
        ("luxmanga", Some("hiatus")) => Some("On Hiatus".into()),
        _ => status,
    }
}
