// SPDX-License-Identifier: Apache-2.0
// Keiyoushi extensions-source 79b9d048. Public filters and link resolution
// for the five English JSON readers. Each guest retains its upstream NOTICE.

fn named_field(id: &str, label: &str) -> FilterDef {
    FilterDef::Text {
        id: id.into(),
        label: label.into(),
    }
}

fn direct_series(key: &str) -> Reply<BookDetails> {
    let tail = path(key)?.trim_end_matches('/');
    // Resolve copied chapter links to their parent without opening the reader.
    if SLUG == "mangauno"
        && let Some(rest) = tail.strip_prefix("r/")
    {
        let (slug, chapter) = rest
            .split_once('/')
            .map_or((rest, None), |(s, c)| (s, Some(c)));
        if chapter.is_some_and(|c| c.is_empty() || !c.bytes().all(|b| b.is_ascii_digit())) {
            return Err(DENIED.into());
        }
        return details(&format!("{BASE}/{PREFIX}/{}", segment(slug)?));
    }
    if SLUG == "toongrab"
        && let Some(rest) = tail.strip_prefix("manga/")
        && let Some((slug, suffix)) = rest.split_once("/chapter-")
    {
        if !suffix
            .parse::<f64>()
            .is_ok_and(|n| n.is_finite() && n >= 0.0)
        {
            return Err(DENIED.into());
        }
        return details(&format!("{BASE}/{PREFIX}/{}", segment(slug)?));
    }
    if SLUG == "manhwah"
        && let Some(cid) = tail.strip_prefix("chapter-detail/")
    {
        let data = api(&format!("chapters/{}", segment(cid)?))?;
        let work = id(&data["data"]["comic_id"])?;
        return details(&format!("{BASE}/{PREFIX}/{work}"));
    }
    if SLUG == "arvenscansnet"
        && let Some(cid) = tail.strip_prefix("reader/")
    {
        let data = api(&format!("chapters/{}", segment(cid)?))?;
        let work = id(&data["work_id"])?;
        let slug = id(&detail(&work)?["slug"])?;
        return details(&format!("{BASE}/{PREFIX}/{slug}"));
    }
    details(key)
}

fn recommendations(key: &str) -> Reply<Vec<BookItem>> {
    if SLUG != "manhwah" {
        return Err(UNSUPPORTED.into());
    }
    let comic = detail(&series(key)?)?;
    let mut books = vec![];
    if let Some(items) = comic["related_comics"].as_array() {
        for item in items.iter().take(128) {
            let target = format!("{BASE}/{PREFIX}/{}", id(&item["id"])?);
            if target != key {
                books.push(BookItem {
                    key: target,
                    title: title(item)?,
                    author: None,
                    cover_url: poster(item),
                });
            }
        }
    }
    Ok(books)
}

fn matching_names(values: &Value, raw: &str, send_id: bool) -> Reply<String> {
    let mut picked = vec![];
    let items = array(values)?;
    for name in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let item = items
            .iter()
            .find(|p| {
                p["name"]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(name))
            })
            .ok_or(INVALID)?;
        let value = if send_id {
            id(&item["id"])?
        } else {
            required(&item["name"])?.to_owned()
        };
        if !picked.contains(&value) {
            picked.push(value);
        }
    }
    if picked.is_empty() {
        return Err(INVALID.into());
    }
    Ok(encode(&picked.join(",")))
}

fn uno_route(n: u32, term: &str, filters: &[FilterValue]) -> Reply<String> {
    let mut route = format!("search/advanced?page={n}&limit=24");
    if !term.is_empty() {
        route.push_str(&format!("&title={term}"));
    }
    let sort = match field(filters, "sort") {
        "Score" => "score",
        "Latest chapter" => "latest",
        "A–Z" => "az",
        "Newest added" => "newest",
        "Oldest added" => "oldest",
        _ => "popularity",
    };
    route.push_str(&format!("&sort={sort}"));
    if MATURE && field(filters, "adult") == "true" {
        route.push_str("&adult=1");
    }
    for (param, values) in [
        ("types", ["Manga", "Manhwa", "Manhua", "Webtoon"]),
        ("statuses", ["Ongoing", "Completed", "Hiatus", "Cancelled"]),
    ] {
        let v = field(filters, param);
        if values.contains(&v) {
            route.push_str(&format!("&{param}={}", v.to_ascii_lowercase()));
        }
    }
    for key in ["yearMin", "yearMax"] {
        let year = field(filters, key);
        if !year.is_empty() {
            if year.len() != 4 || !year.bytes().all(|c| c.is_ascii_digit()) {
                return Err(INVALID.into());
            }
            route.push_str(&format!("&{key}={year}"));
        }
    }
    let min = field(filters, "yearMin");
    let max = field(filters, "yearMax");
    if !min.is_empty() && !max.is_empty() && min > max {
        return Err(INVALID.into());
    }
    if !field(filters, "genres").is_empty() || !field(filters, "tags").is_empty() {
        let options = api("search/facets")?;
        for key in ["genres", "tags"] {
            let value = field(filters, key);
            if !value.is_empty() {
                route.push_str(&format!(
                    "&{key}={}",
                    matching_names(&options[key], value, false)?
                ));
            }
        }
    }
    Ok(route)
}

fn arven_genre(name: &str, n: u32) -> Reply<String> {
    let list = api("genres")?;
    let item = array(&list["data"])?
        .iter()
        .find(|v| {
            v["work_count"].as_u64().unwrap_or(0) > 0
                && v["name_en"]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(name))
        })
        .ok_or(INVALID)?;
    Ok(format!(
        "genres/{}/works?page={n}&limit=24",
        id(&item["slug"])?
    ))
}
