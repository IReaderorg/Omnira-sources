// SPDX-License-Identifier: Apache-2.0
// Upstream title searches can serialize pagination as a decimal string.
fn has_more(total: &Value, page: u32) -> Reply<bool> {
    let last = total
        .as_u64()
        .or_else(|| total.as_str()?.parse().ok())
        .ok_or(INVALID)?;
    Ok(last > u64::from(page))
}

fn unavailable(row: &Value) -> bool {
    ["locked", "isLocked", "isPremium", "isRedacted"]
        .iter()
        .any(|flag| denied(row, flag))
        || row
            .get("hasAccess")
            .is_some_and(|v| v.as_bool() != Some(true))
        || row.get("accessRoles").is_some_and(|roles| {
            !roles.is_null()
                && !roles
                    .as_array()
                    .is_some_and(|v| v.iter().any(|r| r == "reader"))
        })
}

fn upload_images(url: &str, series: &str) -> Reply<Vec<String>> {
    let slug = url.rsplit('/').next().ok_or(DENIED)?;
    let data = match SLUG {
        "baetoon" => next_data(&format!("{url}?_rsc"), &["/seriesId", "/pages"])?,
        "asuratoons" => next_data(url, &["/chapter/images", "/manga/slug"])?,
        "teamshadowi" => next_data(url, &["/pages/0"])?,
        _ => return Err(UNSUPPORTED.into()),
    };
    if unavailable(&data) {
        return Err(DENIED.into());
    }
    let images = match SLUG {
        "baetoon" => {
            if data["seriesId"] != series || data.get("chapterId").is_some_and(|id| id != slug) {
                return Err(DENIED.into());
            }
            &data["pages"]
        }
        "asuratoons" => {
            let chapter = &data["chapter"];
            if data["manga"]["slug"] != series
                || unavailable(chapter)
                || chapter.get("slug").is_some_and(|id| id != slug)
            {
                return Err(DENIED.into());
            }
            &chapter["images"]
        }
        _ => {
            if data.get("seriesSlug").is_some_and(|id| id != series)
                || data
                    .get("number")
                    .is_some_and(|v| scalar(v).as_deref() != Some(slug))
            {
                return Err(DENIED.into());
            }
            &data["pages"]
        }
    };
    array(images)?
        .iter()
        .map(|image| absolute(url, required(image)?))
        .collect()
}
