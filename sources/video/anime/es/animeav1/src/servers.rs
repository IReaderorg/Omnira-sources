// SPDX-License-Identifier: GPL-3.0-or-later
//! Read only the public episode's DUB and SUB data literal. No eval,
//! network requests, player scripts, session materials or header overrides.
use europe_video::{Fail, Result, decode, https, identifier};
use film_controls::{coordinate::excluded, frames::Frames};
use omnira_regional_video::media;
use omnira_source_sdk::content::Track;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const ZILLA: &str = "https://player.zilla-networks.com";

fn rendition(url: &str) -> Option<(String, &'static str)> {
    let url = https(url)?;
    if let Some(path) = url.strip_prefix(ZILLA) {
        // The upstream adapter pairs a public player ID with its HLS form.
        // Do not translate arbitrary hosts, nested paths or signed queries.
        if let Some(id) = path
            .strip_prefix("/play/")
            .or_else(|| path.strip_prefix("/m3u8/"))
        {
            if !identifier(id) || id.contains('.') {
                return None;
            }
            return Some((format!("{ZILLA}/m3u8/{id}"), "hls"));
        }
    }
    let path = url.split('?').next()?;
    let kind = if path.ends_with(".mp4") {
        "mp4"
    } else if path.ends_with(".m3u8") {
        "hls"
    } else {
        return None;
    };
    Some((url.into(), kind))
}

fn data(raw: &str) -> Result<Value> {
    // A bounded object made only of the upstream's named keys, arrays
    // and quoted strings. Keep key-looking text inside URLs untouched.
    let mut rest = raw.trim_start();
    let mut buffer = String::new();
    let mut depth = 0_u8;
    while !rest.is_empty() && buffer.len() <= 64 * 1024 {
        let byte = rest.as_bytes()[0];
        match byte {
            b'{' | b'[' if depth < 4 => depth += 1,
            b'}' | b']' if depth > 0 => depth -= 1,
            b':' | b',' => {}
            b'"' => {
                let mut escaped = false;
                let pos = rest.as_bytes()[1..]
                    .iter()
                    .take(8192)
                    .position(|&v| {
                        if escaped {
                            escaped = false;
                            return false;
                        }
                        escaped = v == b'\\';
                        v == b'"'
                    })
                    .ok_or(Fail::InvalidResponse)?;
                buffer.push_str(&rest[..pos + 2]);
                rest = rest[pos + 2..].trim_start();
                continue;
            }
            b'a'..=b'z' | b'A'..=b'Z' => {
                let (name, tail) = rest.split_once(':').ok_or(Fail::InvalidResponse)?;
                let name = name.trim_end();
                if !matches!(name, "SUB" | "DUB" | "server" | "url") {
                    return Err(Fail::InvalidResponse);
                }
                buffer.push('"');
                buffer.push_str(name);
                buffer.push_str("\":");
                rest = tail.trim_start();
                continue;
            }
            _ => return Err(Fail::InvalidResponse),
        }
        buffer.push(char::from(byte));
        if depth == 0 {
            return decode(&buffer);
        }
        rest = rest[1..].trim_start();
    }
    Err(Fail::InvalidResponse)
}

pub fn list(body: &str) -> Result<Vec<Track>> {
    let mut table = None;
    for tag in body.split("<script").skip(1).take(128) {
        let Some((attrs, code)) = tag.split_once('>') else {
            continue;
        };
        let Some((script, _)) = code.split_once("</script>") else {
            continue;
        };
        if attrs.contains("src=") || script.len() > 512 * 1024 {
            continue;
        }
        for (pos, _) in script.match_indices("embeds:{") {
            if script[..pos].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            if table.is_some() {
                return Err(Fail::InvalidResponse);
            }
            table = Some(data(&script[pos + "embeds:".len()..])?);
        }
    }
    let table = table.ok_or(Fail::Unavailable)?;
    let obj = table.as_object().ok_or(Fail::InvalidResponse)?;
    if obj.keys().any(|k| !matches!(k.as_str(), "DUB" | "SUB")) {
        return Err(Fail::InvalidResponse);
    }
    let mut result = BTreeMap::<String, Track>::new();
    let mut ambiguous = BTreeSet::new();
    for edition in ["SUB", "DUB"] {
        let Some(options) = table[edition].as_array() else {
            continue;
        };
        if options.len() > 24 {
            return Err(Fail::InvalidResponse);
        }
        let mut players = Frames::default();
        for row in options {
            if row.as_object().is_none_or(|item| item.len() != 2) {
                continue;
            }
            let Some(server) = row["server"].as_str().and_then(media::label) else {
                continue;
            };
            let Some(raw) = row["url"].as_str() else {
                continue;
            };
            if excluded(server) {
                continue;
            }
            let Some((url, format)) = rendition(raw) else {
                // A remote player is only a proposal, never a catalog request.
                players.push(raw, server, "anime");
                continue;
            };
            let Some(mut track) = media::video(
                &url,
                Some(format),
                server,
                media::quality(server),
                None,
                None,
                edition,
            ) else {
                continue;
            };
            track.edition = Some(edition.into());
            if result
                .get(&track.key)
                .is_some_and(|prior| prior.url != track.url)
            {
                ambiguous.insert(track.key.clone());
                continue;
            }
            result.insert(track.key.clone(), track);
        }
        for mut proposal in players.into_tracks() {
            proposal.edition = Some(edition.into());
            proposal.key = format!("{edition}.{}", proposal.key);
            result.insert(proposal.key.clone(), proposal);
        }
    }
    result.retain(|key, _| !ambiguous.contains(key));
    Ok(result.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_choices_do_not_collapse_or_change_quoted_ids() {
        let data = r#"<script>const item={embeds:{SUB:[{server:"PlayerZilla",url:"https://player.zilla-networks.com/play/testSUBurl"}],DUB:[{url:"https://player.zilla-networks.com/play/testDUB",server:"PlayerZilla"}]}}</script>"#;
        let tracks = list(data).expect("separate dubbed and subtitled server entries");
        assert_eq!(tracks.len(), 2);
        assert_ne!(tracks[0].key, tracks[1].key);
        assert!(
            tracks
                .iter()
                .any(|t| t.url.as_deref()
                    == Some("https://player.zilla-networks.com/m3u8/testSUBurl"))
        );
    }

    #[test]
    fn retain_the_other_voice_when_a_host_has_conflicting_files() {
        let body = r#"<script>const page={embeds:{SUB:[{server:"Mirror",url:"https://media.example.org/a.mp4"},{server:"Mirror",url:"https://media.example.org/b.mp4"}],DUB:[{server:"Goodstream",url:"https://goodstream.one/embed/Test08"}]}}</script>"#;
        let tracks = list(body).expect("unambiguous dub");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].edition.as_deref(), Some("DUB"));
        assert_eq!(
            tracks[0].deferred_key.as_deref(),
            Some("extract/org.omnira.es.goodstream/e.Test08")
        );
    }

    #[test]
    fn only_declared_public_mapping_or_direct_files() {
        for url in [
            "https://player.zilla-networks.com.example.org/play/id",
            "https://player.zilla-networks.com/play/id?x=1",
            "https://player.zilla-networks.com/play/one/two",
            "https://embed.example.org/play/abc",
        ] {
            assert!(rendition(url).is_none());
        }
        assert!(list(r#"<script>embeds:{DUB:[{server:"HD",url:compute()}]}</script>"#).is_err());
        assert!(list(r#"<script>embeds:{DUB:[],SUB:[]};embeds:{SUB:[]}</script>"#).is_err());
    }
}
