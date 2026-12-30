// SPDX-License-Identifier: Apache-2.0
// Check the series before using its metadata or appending more chapters.
fn check_series(data: &Value, name: &str) -> Reply<()> {
    match SLUG {
        "revivalscans" | "iromanga" if data[IDENT] != name => Err(DENIED.into()),
        "desirescans" if data["series"].get(IDENT).is_some_and(|s| s != name) => Err(DENIED.into()),
        "nexcomic" if !array(&data["series"])?.iter().any(|s| s["slug"] == name) => {
            Err(DENIED.into())
        }
        _ => Ok(()),
    }
}

fn position(page: &Value) -> Option<u64> {
    let n = &page["pageNumber"];
    n.as_u64().or_else(|| n.as_str()?.parse().ok())
}

fn numbered_pages(key: &str, selected: &str) -> Reply<Vec<String>> {
    let (url, work) = key.split_once("?work=").ok_or(DENIED)?;
    let series = work.rsplit('/').next().ok_or(DENIED)?;
    let suffix = url.rsplit('/').next().ok_or(DENIED)?;
    // NexComic's URL carries a chapter ID. Only the fresh selected row
    // supplies the corresponding display number. Desire uses that number
    // directly as the chapter's path segment.
    let (mut data, field, number, src) = if SLUG == "nexcomic" {
        (
            next_data(&format!("{url}.rsc"), &["/chapterNumber", "/pages/0"])?,
            "chapterNumber",
            selected,
            "url",
        )
    } else {
        (
            next_data(url, &["/number", "/pages"])?,
            "number",
            suffix,
            "imageUrl",
        )
    };
    let reported = scalar(&data[field]).ok_or(INVALID)?;
    if (!number.is_empty() && reported != number)
        || data.get("seriesSlug").is_some_and(|s| s != series)
        || denied(&data, "locked")
        || denied(&data, "isPremium")
        || data
            .get("hasAccess")
            .is_some_and(|v| v.as_bool() != Some(true))
    {
        return Err(DENIED.into());
    }
    let pages = data["pages"].as_array_mut().ok_or(INVALID)?;
    if pages
        .iter()
        .any(|p| denied(p, "isRedacted") || position(p).is_none())
    {
        return Err(DENIED.into());
    }
    pages.sort_by_key(position);
    pages
        .iter()
        .map(|p| absolute(url, required(&p[src])?))
        .collect()
}
