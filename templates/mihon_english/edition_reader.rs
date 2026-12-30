// SPDX-License-Identifier: Apache-2.0
// The catalog and the public reader can carry more than one record.
// Use the requested work and its current chapter list as the authority.
fn work_slug(key: &str) -> Reply<&str> {
    let route = path(key)?.trim_end_matches('/');
    let (prefix, tail) = route.split_once('/').ok_or(DENIED)?;
    if prefix != PREFIX {
        return Err(DENIED.into());
    }
    segment(tail)
}

fn matching_work(key: &str, url: &str) -> Reply<()> {
    let resolved = link(key, url)?;
    let work = resolved.split('?').next().ok_or(DENIED)?;
    if work.trim_end_matches('/') != key.trim_end_matches('/') {
        return Err(DENIED.into());
    }
    Ok(())
}

fn edition_document(key: &str, url: &str) -> Reply<Node> {
    matching_work(key, url)?;
    let doc = document(url)?;
    if let Some(a) = doc.select_first("link[rel~=canonical][href]")? {
        matching_work(key, &a.attr("href").ok_or(INVALID)?)?;
    }
    Ok(doc)
}

fn verify_parent(data: &Value, slug: &str) -> Reply<()> {
    if ["mangaSlug", "comicSlug", "seriesSlug"]
        .iter()
        .any(|&k| data.get(k).is_some_and(|v| v != slug))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn unavailable(row: &Value) -> bool {
    [
        "locked",
        "isLocked",
        "isPremium",
        "isRedacted",
        "comingSoon",
    ]
    .iter()
    .any(|&k| row.get(k).is_some_and(|v| v.as_bool() != Some(false)))
        || row
            .get("hasAccess")
            .is_some_and(|v| v.as_bool() != Some(true))
        || (SLUG == "toonhub" && row.get("accessType").is_some_and(|v| v != "free"))
}

fn numeric(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

fn series_metadata(key: &str) -> Reply<Value> {
    let doc = edition_document(key, key)?;
    for script in doc.select("script[type='application/ld+json']")? {
        let html = script.outer_html();
        let Some(body) = html
            .split_once('>')
            .and_then(|(_, v)| v.strip_suffix("</script>"))
        else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(body) else {
            continue;
        };
        let items = value["@graph"]
            .as_array()
            .or_else(|| value.as_array())
            .map_or(std::slice::from_ref(&value), Vec::as_slice);
        for item in items {
            let kind = item["@type"].as_str();
            if !item["name"].is_string()
                || (SLUG == "readcomicsonlinelol" && kind != Some("ComicSeries"))
                || matches!(
                    kind,
                    Some("Organization" | "WebSite" | "Person" | "BreadcrumbList")
                )
            {
                continue;
            }
            if let Some(url) = item["url"].as_str() {
                matching_work(key, url)?;
            }
            return Ok(item.clone());
        }
    }
    Err(INVALID.into())
}

fn selected_reader(key: &str, binding: &str) -> Reply<Vec<String>> {
    let (work, edition) = binding.split_once('#').unwrap_or((binding, ""));
    let slug = if work.is_empty() {
        None
    } else {
        Some(work_slug(work)?)
    };
    let url = key.split_once("?work=").map_or(key, |(url, _)| url);
    let mut data = match SLUG {
        "toonhub" => next_data(url, &["/panels/0"])?,
        "lgbtoon" => next_data(url, &["/initialPages/0"])?,
        "pornhwadbreader" => next_data(url, &["/edition", "/pages/0"])?,
        "eightmusesxxx" => next_data(&format!("{url}?_rsc"), &["/comic/pages/0"])?["comic"].take(),
        "yaoihub" => next_data(url, &["/images/0"])?,
        "readcomicsonlinelol" => next_data(url, &["/pages/0"])?,
        _ => return Err(UNSUPPORTED.into()),
    };
    if let Some(name) = slug {
        verify_parent(&data, name)?;
    }
    if !edition.is_empty()
        && data["edition"]
            .as_str()
            .is_some_and(|s| !s.eq_ignore_ascii_case(edition))
    {
        return Err(DENIED.into());
    }
    if unavailable(&data) {
        return Err(DENIED.into());
    }
    let id = url.trim_end_matches('/').rsplit('/').next().ok_or(DENIED)?;
    if ["chapterSlug", "episodeSlug", "issueSlug"]
        .iter()
        .any(|&k| data.get(k).is_some_and(|s| s != id))
    {
        return Err(DENIED.into());
    }
    let field = match SLUG {
        "toonhub" => "panels",
        "lgbtoon" => "initialPages",
        "yaoihub" => "images",
        _ => "pages",
    };
    let list = data[field].as_array_mut().ok_or(INVALID)?;
    if matches!(SLUG, "toonhub" | "pornhwadbreader") {
        let order = if SLUG == "toonhub" {
            "index"
        } else {
            "ordinal"
        };
        if list.iter().any(|p| numeric(&p[order]).is_none()) {
            return Err(INVALID.into());
        }
        list.sort_by_key(|p| numeric(&p[order]));
    }
    let mut images = vec![];
    for item in list {
        if SLUG == "eightmusesxxx" && item["label"] != "page" {
            continue;
        }
        if unavailable(item) {
            return Err(DENIED.into());
        }
        let value = match SLUG {
            "eightmusesxxx" => &item["image_url"],
            "lgbtoon" => &*item,
            _ => &item["url"],
        };
        images.push(absolute(url, required(value)?)?);
    }
    Ok(images)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    // ToonHub keys already carry the work and are checked by the ABI bridge.
    if SLUG == "toonhub" {
        let (_, tail) = key.split_once("?work=").ok_or(DENIED)?;
        return selected_reader(key, &format!("{BASE}/{tail}"));
    }
    let route = path(key)?.trim_end_matches('/');
    // Older edition links can be opaque same-origin reader paths. Their
    // stored key does not encode a parent. Preserve the original route and
    // check the edition response without fabricating a series identifier.
    if SLUG == "pornhwadbreader" && !route.starts_with("series/") {
        return selected_reader(key, "");
    }
    let (prefix, rest) = route.split_once('/').ok_or(DENIED)?;
    if prefix != PREFIX {
        return Err(DENIED.into());
    }
    let (name, _) = rest.split_once('/').ok_or(DENIED)?;
    let work = format!("{BASE}/{PREFIX}/{}", segment(name)?);
    let row = chapters(&work)?
        .into_iter()
        .find(|row| row.key == key)
        .ok_or(DENIED)?;
    let reader = row.reader.ok_or(INVALID)?;
    (reader.pages)(key, &reader.id)
}
