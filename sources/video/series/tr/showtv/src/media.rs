// SPDX-License-Identifier: GPL-3.0-or-later
//! Literal published media fields only. No JS evaluation or player requests.
use crate::{archive::preview, direct};
use omnira_source_sdk::capabilities::Failure;
use serde_json::Value;

pub fn public_video(html: &str, base: Option<&str>, hosts: &[&str]) -> Result<Vec<Value>, Failure> {
    let body = html
        .replace("\\u002F", "/")
        .replace("\\/", "/")
        .replace("&quot;", "\"")
        .replace("&amp;", "&");
    let mut compact = body.clone();
    compact.retain(|c| !c.is_ascii_whitespace());
    if [
        "\"isAccessibleForFree\":false",
        "\"isPaid\":true",
        "\"requiresLogin\":true",
        "\"drm\":true",
        "\"isPremium\":true",
        "\"isPreview\":true",
        "\"licenseUrl\":",
        "\"keySystem\":",
        "widevine.alpha",
    ]
    .iter()
    .any(|s| compact.contains(s))
    {
        return Err(Failure::Permission);
    }
    let mut tracks = vec![];
    let mut declared = vec![];
    for (pos, _) in body.match_indices(['"', '\'']) {
        let text = &body[pos + 1..];
        let field = || {
            body[body.ceil_char_boundary(pos.saturating_sub(48))..pos]
                .trim_end_matches([' ', '\n', '\t', '\r', ':', '=', '"', '\''])
        };
        if !(text.starts_with("https://") || base.is_some() && field().ends_with("contentUrl")) {
            continue;
        }
        let raw = text;
        let Some(end) = raw[..raw.floor_char_boundary(raw.len().min(4097))]
            .find(['"', '\'', ' ', '\n', '\r', '\t', '<', '>', '\\'])
            .filter(|n| *n <= 4096)
        else {
            continue;
        };
        let link = &raw[..end];
        let path = link.split('?').next().unwrap_or_default();
        if !path.ends_with(".m3u8") && !path.ends_with(".mp4") {
            continue;
        }
        if preview(path) || path.contains("/ads/") || path.contains("/reklam/") {
            continue;
        }
        let url = if link.starts_with("https://") {
            link.into()
        } else {
            if link.starts_with("//") || link.contains(':') {
                continue;
            }
            let Some(root) = base else { continue };
            format!("{root}/{}", link.trim_start_matches('/'))
        };
        let Some((host, _)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
            continue;
        };
        if !hosts.is_empty() && !hosts.contains(&host) {
            continue;
        }
        let Some(track) = direct::stream(&url) else {
            continue;
        };
        let list = if field().ends_with("contentUrl") {
            &mut declared
        } else {
            &mut tracks
        };
        if !list.contains(&track) {
            list.push(track);
        }
        if list.len() > 32 {
            return Err(Failure::InvalidResponse);
        }
    }
    if !declared.is_empty() {
        return Ok(declared);
    }
    // A single fallback video is safe to identify. For a page containing
    // related media, require a declared video or a broadcaster VOD host.
    if hosts.is_empty() && tracks.len() > 1 {
        // Some public VOD pages give several *_720p_800k.mp4 variations
        // of the same video. Reject unrelated pages and recommendations.
        fn asset(raw: &Value) -> Option<&str> {
            let url = raw["url"]
                .as_str()?
                .split('?')
                .next()?
                .strip_suffix(".mp4")?;
            let (before, rate) = url.rsplit_once('_')?;
            if rate.strip_suffix('k')?.parse::<u32>().ok()? == 0 {
                return None;
            }
            let (stem, res) = before.rsplit_once('_')?;
            res.strip_suffix('p')?.parse::<u32>().ok()?;
            Some(stem)
        }
        if let Some(stem) = asset(&tracks[0])
            && tracks.iter().all(|v| asset(v) == Some(stem))
        {
            return Ok(tracks);
        }
        let mut masters = tracks.iter().filter(|t| {
            t["url"]
                .as_str()
                .is_some_and(|s| s.split('?').next().is_some_and(|p| p.ends_with(".m3u8")))
        });
        if let Some(master) = masters.next()
            && masters.next().is_none()
        {
            return Ok(vec![master.clone()]);
        }
        return Err(Failure::Unavailable);
    }
    Ok(tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_hosts_and_declared_fields() {
        let body = r#"<video src="https://cdn.example.test/trailer.mp4"></video>
        {"contentUrl":"S11\/HLS_VOD\/index.m3u8?width=1&amp;height=2"}
        <source src="https://cdn.example.test.evil.test/other.mp4">"#;
        let found = public_video(
            body,
            Some("https://cdn.example.test"),
            &["cdn.example.test"],
        )
        .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0]["url"],
            "https://cdn.example.test/S11/HLS_VOD/index.m3u8?width=1&height=2"
        );
    }
    #[test]
    fn ignores_insecure_and_unrelated_or_locked_tracks() {
        let html = r#"<video src="http://cdn.example.test/file.mp4" data-path="https://cdn.example.test.evil.test/file.mp4"></video>"#;
        assert!(
            public_video(html, None, &["cdn.example.test"])
                .unwrap()
                .is_empty()
        );
        assert!(
            public_video(
                r#"{"isPremium":true,"file":"https://media.example.test/v.mp4"}"#,
                None,
                &[]
            )
            .is_err()
        );
        assert!(public_video(r#"{"file":"https://media.example.test/a.mp4","other":"https://media.example.test/b.mp4"}"#,None,&[]).is_err());
    }
}
