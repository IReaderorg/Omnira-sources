// SPDX-License-Identifier: GPL-3.0-or-later
//! CineStream 13903aa1 invokeFibwatch, standard language film branch.
//! Fixed host from MovieFoxFibwatchExtractor (hungrysturdy 03675774).
//! The selected work gets a public search, detail, and switcher only.
use super::super::{collect, film};
use super::{
    Failure, ImdbTarget, Links, Row, Scope, Site, direct, heading, imdb, normalized, preview, rows,
    split_title, steps,
};
use crate::{catalog, renditions};
use omnira_source_sdk::simple::encode_query_component;
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hasher};

pub(super) const SITE: Site = Site {
    key: "fibwatch",
    name: "Fibwatch",
    origin: "https://fibwatch.art",
};

fn read(url: &str) -> Result<String, Failure> {
    let response = catalog::anonymous_get(url)?;
    if response.headers.iter().any(|(key, value)| {
        key.eq_ignore_ascii_case("cf-mitigated") && value.eq_ignore_ascii_case("challenge")
    }) || response.body.contains("<title>Just a moment...</title>")
    {
        return Err(Failure::Verification);
    }
    catalog::body(response)
}

fn detail(title: &str, cards: &[Row]) -> Result<String, Failure> {
    let (name, _) = split_title(title).ok_or(Failure::Permission)?;
    let expected = normalized(name).ok_or(Failure::Permission)?;
    let mut selected = None;
    for card in cards {
        let [Some(path), heading_text, alt] = card.as_slice() else {
            continue;
        };
        let Some(label) = heading_text
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(alt.as_deref())
        else {
            continue;
        };
        if preview(label)
            || direct::excluded(label)
            || normalized(label).as_ref() != Some(&expected)
                && heading(title, label, None).is_none()
        {
            continue;
        }
        let link = steps::landing(SITE, path)?;
        if selected.as_ref().is_some_and(|old| *old != link) {
            return Err(Failure::Unavailable);
        }
        selected = Some(link);
    }
    selected.ok_or(Failure::Unavailable)
}

fn public(row: &Value) -> bool {
    film::public(row)
        && ["season", "episode", "e"]
            .iter()
            .all(|key| row[*key].is_null())
}

fn files(
    raw: &Value,
    target: &ImdbTarget<'_>,
    video: &str,
    links: &mut Links,
) -> Result<(), Failure> {
    if !public(raw) {
        return Err(Failure::Unavailable);
    }
    let bound = |row: &Value| {
        ["imdb_id", "imdb"]
            .iter()
            .all(|key| row[*key].is_null() || row[*key] == target.imdb)
            && (row["video_id"].is_null()
                || row["video_id"] == video
                || row["video_id"]
                    .as_u64()
                    .is_some_and(|n| n.to_string() == video))
    };
    if target.episode.is_some() || !bound(raw) {
        return Err(Failure::Stale);
    }
    let mut groups = [Vec::new(), Vec::new()];
    let mut malformed = false;
    for (group, picked) in ["current", "popup"].into_iter().zip(&mut groups) {
        if raw[group].is_null() {
            continue;
        }
        let Some(values) = raw[group].as_array().filter(|rows| rows.len() <= 128) else {
            malformed = true;
            continue;
        };
        for row in values {
            if !public(row) || !bound(row) {
                continue;
            }
            let Some(url) = row["url"].as_str() else {
                continue;
            };
            let url = if url.starts_with('/') && !url.starts_with("//") {
                format!("{}{url}", SITE.origin)
            } else {
                url.to_owned()
            };
            let Some(origin) = renditions::candidate(&url) else {
                continue;
            };
            let path = url[origin.len()..].split('?').next().unwrap_or_default();
            let Some((_, ext)) = path.rsplit_once('.') else {
                continue;
            };
            if !matches!(ext.to_ascii_lowercase().as_str(), "mp4" | "m3u8")
                || film::player_origin(&url)
                || film::named_page(&url)
                || !Scope::Film.permits("", path)
                || path.split('/').any(|p| matches!(p, "." | ".."))
            {
                continue;
            }
            let Ok(expires) = film::deadline(&[raw, row]) else {
                continue;
            };
            let mut stable = DefaultHasher::new();
            stable.write(origin.as_bytes());
            stable.write_u8(0);
            stable.write(path.as_bytes());
            picked.push(json!({
                "url": url,
                "id": stable.finish(),
                "server": SITE.name,
                "quality": row["res"],
                "format": row["format"],
                "mimeType": row["mimeType"],
                "contentType": row["contentType"],
                "type": row["type"],
                "isM3U8": row["isM3U8"],
                "name": path.rsplit('/').next(),
                "expiresAt": expires,
            }));
        }
    }
    // Keep both switcher groups inside the shared 128-row projection.
    // Validate the file and its format before coalescing URL renewals.
    let [mut current, popup] = groups;
    current.truncate(128 - popup.len().min(64));
    current.extend(popup.into_iter().take(128 - current.len()));
    match collect(&current, &[], links) {
        Err(Failure::Unavailable) if malformed => Err(Failure::InvalidResponse),
        result => result,
    }
}

pub(super) fn resolve(
    target: &ImdbTarget<'_>,
    title: &str,
    links: &mut Links,
) -> Result<film::Choices, Failure> {
    if target.episode.is_some() || !crate::STEPS.supported() {
        return Err(Failure::Unsupported);
    }
    let (name, _) = split_title(title).ok_or(Failure::Permission)?;
    if title.len() > 256
        || preview(name)
        || direct::excluded(name)
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control)
        || !name.chars().any(char::is_alphanumeric)
    {
        return Err(Failure::Permission);
    }
    let query = encode_query_component(name).replace("%20", "+");
    let search = format!("{}/search?keyword={query}&page_id=1", SITE.origin);
    let hits = rows(
        &read(&search)?,
        "div.video-thumb",
        &[
            ("a[href]:not([onclick])", "href"),
            ("p.hptag", ""),
            ("img", "alt"),
        ],
    )?;
    let page = read(&detail(title, &hits)?)?;
    imdb(
        target.imdb,
        &rows(&page, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?,
    )?;
    let ids = rows(&page, "input#video-id", &[("", "value")])?;
    let [row] = ids.as_slice() else {
        return Err(Failure::Unavailable);
    };
    let [Some(video)] = row.as_slice() else {
        return Err(Failure::InvalidResponse);
    };
    if !(1..=64).contains(&video.len())
        || !video
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(Failure::InvalidResponse);
    }
    let response = read(&format!(
        "{}/ajax/resolution_switcher.php?video_id={video}",
        SITE.origin
    ))?;
    if response.len() > 128 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let reply: Value = serde_json::from_str(&response).map_err(|_| Failure::InvalidResponse)?;
    files(&reply, target, video, links)?;
    film::Choices::default().finish(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    #[test]
    fn no_first_hit_fallback_or_cross_site_article() {
        let card = |name: &str, path: &str| vec![Some(path.into()), None, Some(name.into())];
        let requested = "Quiet River (2021)";
        let rows = [
            card("Quiet River 2", "/wrong/"),
            card("Quiet River", "/selected/"),
        ];
        assert_eq!(
            detail(requested, &rows).unwrap(),
            format!("{}/selected/", SITE.origin)
        );
        assert!(detail(requested, &rows[..1]).is_err());
        assert!(detail(requested, &[card("Quiet River", "//another.example/")]).is_err());
        assert!(
            detail(
                requested,
                &[card("Quiet River", "/one/"), card("Quiet River", "/two/")]
            )
            .is_err()
        );
    }

    #[test]
    fn unusable_current_entries_never_crowd_out_the_popup() {
        let id = ImdbTarget::parse("tt9100205").unwrap();
        let mut links = Links::default();
        let bad = json!({"url":"/films/river.mp4","format":"hls","res":"1080p"});
        let body = json!({
            "video_id":12,
            "current":vec![bad; 128],
            "popup":[{"url":"/films/river.mp4","format":"mp4","res":"720p"}]
        });
        files(&body, &id, "12", &mut links).unwrap();
        let result = links.segment(Edition::movie(), "renditions").unwrap();
        assert_eq!(result.tracks.len(), 1);
        assert_eq!(result.tracks[0].label, "720p");
    }

    #[test]
    fn switcher_keeps_direct_variants_not_wrappers_or_protected_results() {
        let id = ImdbTarget::parse("tt9100205").unwrap();
        let mut links = Links::default();
        let mut response = json!({
            "video_id":12, "expiresAt":2_100_000_000,
            "current":[{"url":"/media/first.mp4","res":"720p"}],
            "popup":[
                {"url":"/media/first.mp4","res":"720p"},
                {"url":"https://media.example.org/other.m3u8","res":"1080p","expires_at":2_000_000_000},
                {"url":"/watch?destination=other.mp4"},
                {"url":"/media/trailer.mp4"},
                {"url":"/media/private.mp4","headers":{}},
                {"url":"/media/other.mp4","video_id":13}
            ]
        });
        files(&response, &id, "12", &mut links).unwrap();
        let tracks = links
            .segment(Edition::movie(), "renditions")
            .unwrap()
            .tracks;
        assert_eq!(tracks.len(), 2);
        assert!(
            tracks
                .iter()
                .any(|t| t.adaptive && t.expires_at == Some(2_000_000_000))
        );
        response["video_id"] = json!(13);
        assert!(matches!(
            files(&response, &id, "12", &mut Links::default()),
            Err(Failure::Stale)
        ));
        response["video_id"] = json!(12);
        response["popup"] = json!([]);
        response["current"] = json!([{"url":"https://other.example.org/redirect"}]);
        assert!(files(&response, &id, "12", &mut Links::default()).is_err());
    }
}
