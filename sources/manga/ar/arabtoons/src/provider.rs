pub use crate::api::{catalog, details, filters, validate};
use crate::{CONFIG, SITE, api, reader::*, shared::direct};
use omnira_source_sdk::simple::encode_query_component;

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut page = api::chapters(path, n)?;
    for row in &mut page.chapters {
        if let Some(number) = row.number {
            let prefix = format!("الفصل {number}");
            if row.title != prefix && !row.title.starts_with(&format!("{prefix} - ")) {
                row.title = format!("{prefix} - {}", row.title);
            }
        }
    }
    Ok(page)
}

// Each value is one storage path segment, never a URL or a pre-encoded path.
// Match HttpUrl.addPathSegment while rejecting separators and dot segments.
fn segment(value: &Value) -> ResultOf<String> {
    let name = required(value)?;
    if name.len() > 384
        || name.starts_with('.')
        || name.contains(['/', '\\', '%', '?', '#', ':'])
        || name.chars().any(char::is_control)
    {
        return Err(DENIED.into());
    }
    Ok(encode_query_component(name))
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let route = CONFIG.reader[0]
        .replace("{work}", api::clean(path)?)
        .replace("{chapter}", api::clean(id)?);
    let url = format!("{SITE}{route}");
    let response = json(&url)?;
    let data = &response["data"];
    if response["success"] == false || !api::readable(data) {
        return Err(DENIED.into());
    }
    let work = segment(&data["mangaDir"])?;
    let chapter = segment(&data["chapterDir"])?;
    let base = format!("{SITE}/storage/mangas/{work}/{chapter}");
    let mut images = Vec::new();
    for file in array(&data["images"])? {
        images.push(format!("{base}/{}", segment(&file["name"])?));
    }
    direct(images)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_segment_stays_inside_the_selected_chapter() {
        for invalid in [
            "..",
            "www.test/x",
            "//example.invalid",
            "%2F",
            "a?b",
            "a#b",
            "a\\b",
        ] {
            assert_eq!(
                segment(&Value::from(invalid)).err().as_deref(),
                Some(DENIED)
            );
        }
        assert_eq!(
            segment(&Value::from("first page.webp")).as_deref(),
            Ok("first%20page.webp")
        );
    }
}
