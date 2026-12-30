pub use crate::api::{catalog, details, filters, validate};
use crate::{CONFIG, api, reader::*, shared::direct};

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    // The API serves descending slices. Preserve oldest-first reading order
    // across the page boundary and deduplicate overlapping episode IDs.
    api::complete_index(path, n, |path, page| {
        let url = CONFIG.index[0]
            .replace("{work}", api::clean(path)?)
            .replace("{page}", &page.to_string());
        let body = json(&url)?;
        if body["success"] == false {
            return Err("source.unavailable".into());
        }
        let rows = array(&body["data"])?;
        if rows.len() > 100 {
            return Err(LIMIT.into());
        }
        let mut chapters = Vec::new();
        let mut dates = Vec::new();
        for row in rows.iter().rev() {
            if !api::readable(row)
                || row.get("mangaID").is_some_and(|id| id != path)
                || row
                    .get("publishStatus")
                    .is_some_and(|status| status != "published")
            {
                continue;
            }
            let id = api::scalar(&row["id"])?;
            let number = api::string(&row["number"])
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|n| n.is_finite());
            let title = match (number, api::string(&row["title"])) {
                (Some(n), Some(title)) => format!("الفصل {n} - {title}"),
                (Some(n), None) => format!("الفصل {n}"),
                (None, Some(title)) => title,
                (None, None) => "الفصل".into(),
            };
            chapters.push(chapter(path, api::clean(&id)?, &title, number)?);
            dates.push(api::string(&row["createdAt"]).unwrap_or_default());
        }
        if chapters.is_empty() && !rows.is_empty() {
            return Err(DENIED.into());
        }
        api::times(&mut chapters, &dates, None)?;
        Ok(ChapterPage {
            chapters,
            has_next_page: rows.len() == 100,
        })
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let url = CONFIG.reader[0]
        .replace("{work}", api::clean(path)?)
        .replace("{chapter}", api::clean(id)?);
    let body = json(&url)?;
    let data = &body["data"];
    if body["success"] == false
        || !api::readable(data)
        || data.get("mangaID").is_some_and(|parent| parent != path)
        || data
            .get("id")
            .is_some_and(|value| api::string(value).as_deref() != Some(id))
    {
        return Err(DENIED.into());
    }
    let mut pages = Vec::new();
    for item in array(&data["images"])? {
        let file = required(item)?;
        // The DTO contains paths beneath uploads, not additional origins.
        if file.starts_with("//") || file.contains(':') {
            return Err(DENIED.into());
        }
        let path = format!("uploads/{}", file.trim_start_matches('/'));
        if local_path(&path)? != path || path.ends_with('/') {
            return Err(DENIED.into());
        }
        pages.push(format!("{}/{path}", crate::ORIGINS[1]));
    }
    direct(pages)
}
