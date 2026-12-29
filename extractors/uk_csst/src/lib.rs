// SPDX-License-Identifier: GPL-3.0-only
//! Only the catalog's public, single-segment embed ID crosses the boundary.
//! No redirects, cookies, referrers, scripts, HLS probes or protection handling.
use europe_video::{Fail, Result as Lookup, get};
use omnira_regional_video::media;
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, RESOLVE},
    content::{Page, Request, Track},
    host::html::Node,
    protocol::SourceManifest,
    templates::{extractor, media::Edition, playback::Links},
};
use std::{collections::BTreeMap, hash::{DefaultHasher, Hasher}};

#[derive(Default)]
struct Csst;
omnira_source_sdk::export_extended_source!(Csst);

const HOSTS: [(&str, &str); 3] = [
    ("csst", "https://csst.online"),
    ("site", "https://monstro.site"),
    ("online", "https://monstro.online"),
];

impl Source for Csst {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.omnira.uk.csst".into(),
            name: "CSST".into(),
            lang: "uk".into(),
            version: 1,
            nsfw: false,
            base_urls: HOSTS.iter().map(|(_, url)| (*url).into()).collect(),
            supports_latest: false,
            description: "Вибране відео CSST або Monstro. Прямі варіанти якості й субтитри.".into(),
        }
    }
}

fn embed(key: &str) -> Lookup<String> {
    let (site, id) = key.split_once('.').ok_or(Fail::Permission)?;
    let (_, origin) = HOSTS.iter().find(|(code, _)| *code == site).ok_or(Fail::Permission)?;
    if !(1..=96).contains(&id.len())
        || !id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return Err(Fail::Permission);
    }
    Ok(format!("{origin}/embed/{id}"))
}

// Read only a flat, literal field in the selected player configuration.
// Escapes other than the optional JSON forward slash are not URL data.
fn literal<'a>(object: &'a str, name: &str) -> Lookup<Option<&'a str>> {
    let mut value = None;
    for (offset, _) in object.match_indices(name) {
        let prefix = object[..offset].trim_end_matches(['\'', '"']).trim_end();
        let rest = object[offset + name.len()..].trim_start_matches(['\'', '"']).trim_start();
        let Some(rest) = rest.strip_prefix(':') else { continue };
        if !prefix.ends_with(['{', ',']) { continue; }
        let rest = rest.trim_start();
        let Some(quote @ ('\'' | '"')) = rest.chars().next() else { return Err(Fail::Unavailable) };
        let (raw, end) = rest[1..].split_once(quote).ok_or(Fail::InvalidResponse)?;
        if !end.trim_start().starts_with([',', '}']) || value.replace(raw).is_some() {
            return Err(Fail::InvalidResponse);
        }
    }
    Ok(value)
}

fn sources(script: &str) -> Lookup<Option<(&str, &str)>> {
    if !script.contains("file") { return Ok(None); }
    // Never splice a subtitle or a quality from a second player, another
    // object on the same page, a comment or a dynamically-built expression.
    let (start, end) = (script.find('{'), script.rfind('}'));
    let (Some(start), Some(end)) = (start, end) else { return Ok(None) };
    let suffix = script[end + 1..].trim().trim_end_matches(';').trim();
    if start >= end || script[..start].contains(['/', '\'', '"', '}'])
        || script[start + 1..end].contains(['{', '}'])
        || !matches!(suffix, "" | ")")
    {
        return Err(Fail::InvalidResponse);
    }
    let object = &script[start..=end];
    let Some(raw) = literal(object, "file")? else { return Ok(None) };
    let lower: String = script.chars().filter(|c| !c.is_whitespace() && !matches!(*c, '\'' | '"'))
        .map(|c| c.to_ascii_lowercase()).collect();
    if ["widevine", "keysystem", "license:", "licenseurl", "encrypted", "protected:", "drm:",
        "referer:", "referrer:", "headers:", "cookie:", "authorization:", "eval(", "premium:",
        "trailer:", "preview:", "requireslogin:", "requiresauth:"]
        .iter().any(|key| lower.contains(*key))
    {
        return Err(Fail::Permission);
    }
    let subs = literal(object, "subtitle")?.unwrap_or_default();
    Ok(Some((raw, subs)))
}

fn entries(raw: &str, subtitle: bool, out: &mut BTreeMap<String, Track>) -> Lookup<()> {
    if raw.len() > 64 * 1024 || raw.split(',').count() > 32 { return Err(Fail::InvalidResponse); }
    for value in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (label, target) = if let Some(spec) = value.strip_prefix('[') {
            spec.split_once(']').ok_or(Fail::InvalidResponse)?
        } else { ("", value) };
        let label = label.trim();
        let target = target.trim().replace("\\/", "/");
        let url = if target.starts_with("//") { format!("https:{target}") } else { target };
        let track = if subtitle {
            let display = if label.is_empty() { "Субтитри" } else { label };
            if display.len() > 64 || !display.chars().all(|c| c.is_alphanumeric() || " -_()[]+".contains(c)) {
                continue;
            }
            let lang = match label.to_lowercase().as_str() {
                "uk" | "українська" | "українські" => "uk",
                "en" | "англійська" | "english" => "en",
                _ => "und",
            };
            let Some(mut track) = media::caption(&url, lang, None) else { continue };
            track.label = display.into();
            let mut variant = DefaultHasher::new();
            variant.write(display.as_bytes());
            track.key = format!("{}:{:x}", track.key, variant.finish());
            track
        } else {
            let Some(track) = media::video(&url, None, "CSST", media::quality(label), None, None, "main") else { continue };
            track
        };
        if out.get(&track.key).is_some_and(|old| old.url != track.url) {
            return Err(Fail::InvalidResponse);
        }
        out.insert(track.key.clone(), track);
    }
    Ok(())
}

fn add(script: &str, links: &mut Links) -> Lookup<bool> {
    if script.len() > 192 * 1024 { return Err(Fail::InvalidResponse); }
    let Some((files, subs)) = sources(script)? else { return Ok(false) };
    let mut choices = BTreeMap::new();
    entries(files, false, &mut choices)?;
    if choices.is_empty() { return Err(Fail::Unavailable); }
    let mut videos: Vec<_> = choices.into_values().collect();
    videos.sort_by_key(|v| std::cmp::Reverse(media::quality(&v.label).unwrap_or_default()));
    for track in videos { links.add(track)?; }
    let mut captions = BTreeMap::new();
    entries(subs, true, &mut captions)?;
    for track in captions.into_values() { links.add(track)?; }
    Ok(true)
}

impl ExtendedSource for Csst {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.push(RESOLVE.required());
        features
    }

    fn resolve(&self, request: &Request) -> Lookup<Page> {
        extractor::respond(request, |key, cursor| {
            if cursor.is_some() { return Err(Fail::Stale); }
            let html = get(&embed(key)?)?;
            let doc = Node::parse(&html).map_err(|_| Fail::InvalidResponse)?;
            let scripts = doc.select("script:not([src])").map_err(|_| Fail::InvalidResponse)?;
            if scripts.len() > 64 { return Err(Fail::InvalidResponse); }
            let mut links = Links::default();
            let mut chosen = false;
            for node in scripts {
                let script = node.text();
                if add(&script, &mut links)? {
                    if chosen { return Err(Fail::InvalidResponse); }
                    chosen = true;
                }
            }
            if !chosen { return Err(Fail::Unavailable); }
            let edition = Edition::video();
            let part = edition.part("selection", "CSST", vec![links.segment(edition, "renditions")?]);
            Ok(edition.work(key, "CSST", vec![part]).into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mapped_origins_and_one_public_identifier() {
        assert_eq!(embed("online.take_2").unwrap(), "https://monstro.online/embed/take_2");
        for bad in ["csst.a.b", "cc.a", "site.x/y", "online.x?a", "site.", "csst.https://example.org"] {
            assert!(embed(bad).is_err());
        }
    }

    #[test]
    fn literal_qualities_and_labelled_sidecars_have_separate_identity() {
        let body = r#"new Playerjs({file:'[480p]https://cdn.example.org/a.mp4,[720p]https://cdn.example.org/b.m3u8',subtitle:"[Повні]https://cc.example.org/a.srt,[Написи]https://cc.example.org/b.vtt"});"#;
        let mut links = Links::default();
        assert!(add(body, &mut links).unwrap());
        let tracks = links.segment(Edition::video(), "video").unwrap().tracks;
        assert_eq!(tracks.len(), 4);
        assert_eq!(tracks[0].label, "720p");
        assert_ne!(tracks[2].key, tracks[3].key);
        assert!(tracks.iter().all(|t| !t.download));
    }

    #[test]
    fn expressions_competing_players_and_protected_entries_fail_closed() {
        for body in [
            "{file:dynamic()}",
            "new Playerjs({file:'https://cdn.example.org/a.mp4'});new Playerjs({subtitle:'https://cc.example.org/b.vtt'});",
            "// {file:'https://cdn.example.org/a.mp4'}",
            "{file:'https://cdn.example.org/a.mp4'} + other;",
            "{file:'https://cdn.example.org/a.mp4'+part}",
            "{file:'https://cdn.example.org/a.mp4',file:'https://cdn.example.org/b.mp4'}",
            "{drm:true,file:'https://cdn.example.org/a.mp4'}",
            "{file:'https://player.example.org/watch'}",
        ] {
            assert!(add(body, &mut Links::default()).is_err());
        }
    }
}
