// SPDX-License-Identifier: Apache-2.0
// These APIs can serialize widths and page positions as decimal strings.
fn unsigned(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

fn candidate(v: &Value) -> Option<&str> {
    v.as_str()
        .map(str::trim)
        .filter(|s| absolute(BASE, s).is_ok())
}

fn widest(image: &Value) -> Reply<&str> {
    array(&image["webp"])?
        .iter()
        .filter_map(|v| Some((unsigned(&v["width"])?, candidate(&v["url"])?)))
        .max_by_key(|v| v.0)
        .map(|v| v.1)
        .ok_or_else(|| INVALID.into())
}

fn tidal_image(webp: &Value) -> Reply<&str> {
    if let Some(src) = candidate(webp) {
        return Ok(src);
    }
    webp.as_object()
        .ok_or(INVALID)?
        .iter()
        .filter_map(|(width, value)| Some((width.parse::<u64>().ok()?, candidate(value)?)))
        .max_by_key(|v| v.0)
        .map(|v| v.1)
        .ok_or_else(|| INVALID.into())
}

// The public chapter number is not its API ID. Use the already checked
// chapter row in resolve, keeping the existing ABI 1 chapter keys intact.
fn paradise_pages(_: &str, id: &str) -> Reply<Vec<String>> {
    ordered_images(api(&format!("chapters/{}/pages", segment(id)?))?)
}

fn ordered_images(mut payload: Value) -> Reply<Vec<String>> {
    let entries = payload.as_array_mut().ok_or(INVALID)?;
    let field = match SLUG {
        "inkora" => "page",
        "stonescape" => "pageNumber",
        "magusmanga" => "order",
        "paradisescans" => "page_number",
        _ => "",
    };
    // StoneScape's alternate image list can omit all page numbers.
    if !field.is_empty() && (SLUG != "stonescape" || entries.iter().any(|p| !p[field].is_null())) {
        if entries.iter().any(|p| unsigned(&p[field]).is_none()) {
            return Err(INVALID.into());
        }
        entries.sort_by_key(|p| unsigned(&p[field]));
    }
    let mut pages = vec![];
    for v in entries {
        let src = match SLUG {
            "inkora" => required(&v["img"])?,
            "paradisescans" => required(&v["image_url"])?,
            "mangade" => required(&v["image"])?,
            "magusmanga" | "stonescape" => required(&v["url"])?,
            "luxmanga" => required(v)?,
            "kodansha" => widest(&v["image"])?,
            "tidalscans" => tidal_image(&v["src"]["webp"])?,
            _ => return Err(UNSUPPORTED.into()),
        };
        pages.push(absolute(if SLUG == "luxmanga" { API } else { BASE }, src)?);
    }
    if SLUG == "magusmanga" && pages.iter().all(|p| filename_number(p).is_some()) {
        pages.sort_by_key(|p| filename_number(p));
    }
    Ok(pages)
}
