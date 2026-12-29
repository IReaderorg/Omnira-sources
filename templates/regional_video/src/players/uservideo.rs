// SPDX-License-Identifier: Apache-2.0
//! Uservideo's one-host, one-item public list. No proxy, cross-site hop,
//! derived ticket, alternate user agent or player header.
use super::{
    USERVIDEO, declarations,
    literal::{self, Layout},
    page_scope, renditions,
};
use crate::{
    episode, media,
    web::{self, Result},
};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use serde::{Deserialize, de::IgnoredAny};

fn quoted(raw: &str) -> Option<&str> {
    raw.trim().strip_prefix('"')?.strip_suffix('"')
}

fn list_path(page: &str, script: &str) -> Result<String> {
    let key = USERVIDEO.asset(page).ok_or(Failure::Permission)?;
    if script.len() > 1024 {
        return Err(Failure::InvalidResponse);
    }
    let mut host = None;
    let mut item = None;
    for statement in script.trim().trim_end_matches(';').split(';') {
        let (name, value) = statement.split_once('=').ok_or(Failure::Unavailable)?;
        let name = name.trim();
        let name = ["var ", "const ", "let "]
            .iter()
            .find_map(|&word| name.strip_prefix(word))
            .unwrap_or(name);
        match name {
            "hosts" if host.is_none() => {
                let array = value
                    .trim()
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .ok_or(Failure::Unavailable)?;
                host = Some(quoted(array).ok_or(Failure::Unavailable)?);
            }
            "servers" if item.is_none() => {
                item = Some(quoted(value).ok_or(Failure::Unavailable)?);
            }
            _ => return Err(Failure::Unavailable),
        }
    }
    if host != Some(USERVIDEO.origin) {
        return Err(Failure::Permission);
    }
    let id = item.ok_or(Failure::Unavailable)?;
    // Never promote opaque session state or another file to a server ID.
    if key.rsplit('.').next() != Some(id) {
        return Err(Failure::Stale);
    }
    Ok(format!("{}/s/{id}", USERVIDEO.origin))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublicList {
    #[serde(rename = "sources")]
    _sources: IgnoredAny,
    #[serde(rename = "title")]
    _title: Option<String>,
    #[serde(rename = "tracks")]
    _tracks: Option<IgnoredAny>,
}

fn sources(page: &str, body: &str, scope: episode::Coordinates) -> Result<Vec<Track>> {
    // Only JSON containing the published sources array. Do not accept a
    // script or fall through to a different player's root-level src.
    if body.len() > 65_536 || !body.trim_start().starts_with('{') {
        return Err(Failure::InvalidResponse);
    }
    serde_json::from_str::<PublicList>(body).map_err(|_| Failure::InvalidResponse)?;
    let mut config = literal::parse(body, Layout::Wibu)?;
    config.fallback_height = media::quality(page);
    renditions::collect(
        USERVIDEO.origin,
        USERVIDEO.name,
        Layout::Wibu,
        scope,
        config,
    )
}

pub fn listed(
    page: &str,
    body: &str,
    get: impl FnOnce(&str, &str) -> Result<String>,
) -> Result<Vec<Track>> {
    let scope = page_scope(body)?;
    let scripts = declarations(body)?;
    let mut entries = scripts
        .iter()
        .filter_map(|row| web::field(row, 0))
        .filter(|s| s.contains("hosts") && s.contains("servers"));
    let declaration = entries.next().ok_or(Failure::Unavailable)?;
    if entries.next().is_some() {
        return Err(Failure::InvalidResponse);
    }
    let target = list_path(page, declaration)?;
    let body = get(USERVIDEO.origin, &target)?;
    sources(page, &body, scope)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_original_host_and_item_can_name_a_metadata_request() {
        let url = "https://uservideo.xyz/e/Item09";
        let script = r#"var hosts = ["https://uservideo.xyz"]; var servers = "Item09";"#;
        assert_eq!(
            list_path(url, script).expect("same origin"),
            "https://uservideo.xyz/s/Item09"
        );
        assert!(list_path(url, &script.replace("Item09", "Other09")).is_err());
        assert!(
            list_path(
                url,
                &script.replace("uservideo.xyz", "uservideo.xyz.example.org")
            )
            .is_err()
        );
        assert!(list_path(url, &format!("{script} next()")).is_err());
        assert!(list_path(url, &script.replace("Item09", "Item09?part=2")).is_err());
    }

    #[test]
    fn explicit_height_beats_the_public_page_hint() {
        let json = r#"{"sources":[{"src":"https://cdn.example.org/file.mp4"},{"src":"https://cdn.example.org/other.1080p.mp4"}]}"#;
        let tracks = sources("https://uservideo.xyz/v/Item_720p", json, (None, None))
            .expect("literal public sources");
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].label, "720p");
        assert_eq!(tracks[1].label, "1080p");
    }
}
