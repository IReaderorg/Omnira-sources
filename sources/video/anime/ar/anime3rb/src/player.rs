// SPDX-License-Identifier: Apache-2.0
use super::Anime3rb;
use omnira_regional_video::{
    media,
    web::{self, Result, Web},
};
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hasher},
};

fn clear(url: &str) -> Option<&str> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    if url.len() > 4096 || url.contains(['?', '#', '%', '@', '\\']) || url.matches("://").count() != 1
        || host == "vid3rb.com" || host.ends_with(".vid3rb.com")
        || path.split('/').any(|s|matches!(s.to_ascii_lowercase().as_str(),
            "" | "." | ".." | "download" | "private" | "preview" | "ad" | "ads" | "trailer" |
            "proxy" | "vip" | "premium" | "drm" | "embed" | "player"))
    {
        return None;
    }
    Some(host)
}

// Only an explicitly listed public player on the installed site can consume
// the second GET. A cross-origin iframe needs its own approved extractor.
fn same_site(url: &str) -> Option<&str> {
    let tail = url.strip_prefix(Anime3rb::BASE)?.strip_prefix('/')?;
    let (kind, id) = web::route(tail).ok()?.trim_end_matches('/').split_once('/')?;
    (matches!(kind, "player" | "embed") && !id.contains('/')).then_some(url)
}

fn height(label: &str) -> Option<u32> {
    media::quality(label).or_else(||label.parse().ok().filter(|n| (1..=8192).contains(n)))
}

struct Candidates<'a> {
    links: &'a mut Links,
    emitted: BTreeSet<String>,
    players: BTreeSet<String>,
}

impl Candidates<'_> {
    fn source(&mut self, page: &str, raw: &str, mime: Option<&str>, label: Option<&str>) -> Result<()> {
        let Some(url) = web::direct_url(page, raw) else { return Ok(()) };
        if same_site(&url).is_some() {
            self.players.insert(url);
            return Ok(());
        }
        let Some(host) = clear(&url) else { return Ok(()) };
        let mut descriptor = DefaultHasher::new();
        descriptor.write(host.as_bytes());
        let quality = label.and_then(height).or_else(||media::quality(url.rsplit('/').next()?));
        if let Some(track) = media::video(&url, mime, Anime3rb::NAME, quality, None, None,
                                         &descriptor.finish().to_string())
            && self.emitted.insert(url)
        {
            self.links.add(track)?;
        }
        Ok(())
    }

    fn inline(&mut self, page: &str, html: &str) -> Result<()> {
        let videos = web::rows(html, "video:not(.trailer):not(.ad):not([hidden])", &[("", "id")], 16)?;
        if videos.len() > 1 { return Err(Failure::Unavailable); }
        if !videos.is_empty() {
            let root = "video:not(.trailer):not(.ad):not(.preview):not([hidden]):not([data-drm]):not([data-encrypted]):not([data-headers]):not([data-license]):not([data-premium])";
            let selector = format!("{root},{root} source[src],{root} track[src][srclang]");
            for row in web::rows(html,&selector,&[
                ("","src"),("","type"),("","label"),("","size"),("","kind"),("","srclang"),
                ("","data-quality"),("","data-drm"),("","data-encrypted"),("","data-premium"),
                ("","data-license"),("","data-headers"),("","data-preview"),("","hidden"),
            ],64)? {
                if row[7..].iter().any(Option::is_some) { continue; }
                let Some(raw) = web::field(&row,0) else { continue };
                let mime = web::field(&row,1);
                match (web::field(&row,4),web::field(&row,5)) {
                    (Some("captions" | "subtitles") | None, Some(language)) => {
                        if let Some(url) = web::direct_url(page, raw)
                            && clear(&url).is_some()
                            && let Some(track) = media::caption(&url,language,mime)
                        {
                            self.links.add(track)?;
                        }
                    }
                    (None, None) => self.source(page, raw, mime,
                        [6,3,2].into_iter().find_map(|i|web::field(&row,i)))?,
                    _ => {}
                }
            }
        }
        for row in web::rows(html,
            "iframe[src], frame[src], [data-video-source], [data-source], [data-embed-url], \
             [data-video-url], [data-player-url]",
            &[("","src"),("","data-video-source"),("","data-source"),("","data-embed-url"),
              ("","data-video-url"),("","data-player-url"),("","data-quality"),("","data-drm"),
              ("","data-encrypted"),("","data-premium"),("","data-headers"),("","data-preview"),
              ("","hidden"),("","data-license"),("","class")], 64)?
        {
            if row[7..14].iter().any(Option::is_some)
                || web::field(&row,14).is_some_and(|s|s.split_whitespace().any(|k|
                    matches!(k,"ad"|"trailer"|"preview"|"download"|"premium"))) { continue; }
            for raw in (0..6).filter_map(|n|web::field(&row,n)) {
                self.source(page,raw,None,web::field(&row,6))?;
            }
        }
        Ok(())
    }

    fn static_choices(&mut self, page:&str, html:&str) -> Result<()> {
        if !html.contains("<script") { return Ok(()); }
        let mut left = 64;
        for row in web::rows(html, "script:not([src]):not([type]),script:not([src])[type='text/javascript']",
                             &[("","")], 64)? {
            let Some(records) = web::field(&row,0).and_then(published) else { continue };
            if records.len() > left { return Err(Failure::InvalidResponse); }
            left -= records.len();
            for item in &records {
                if let Some((file, mime, label)) = fields(item) {
                    self.source(page, file, mime, label)?;
                }
            }
        }
        Ok(())
    }
}

// A complete JSON assignment only. No client code, dynamic expressions,
// protected object fields or URL reconstruction.
fn published(script: &str) -> Option<Vec<Value>> {
    if script.len() > 32768 { return None; }
    let (name, value) = script.trim().split_once('=')?;
    let name = name.trim();
    let name = ["const ", "let ", "var ", "window."].iter()
        .find_map(|&s|name.strip_prefix(s)).unwrap_or(name).trim();
    let value = value.trim();
    let json: Value = serde_json::from_str(value.strip_suffix(';').unwrap_or(value)).ok()?;
    match (name, json) {
        ("video_sources" | "videoSources" | "videos" | "sources", Value::Array(rows)) => Some(rows),
        ("video_url" | "videoUrl" | "player_url" | "playerUrl" | "embed_url" | "embedUrl", Value::String(raw)) =>
            Some(vec![serde_json::json!({"src":raw})]),
        _ => None,
    }
}

type File<'a> = (&'a str, Option<&'a str>, Option<&'a str>);

fn fields(row:&Value) -> Option<File<'_>> {
    let entry = row.as_object()?;
    let mut file = None;
    let mut label = None;
    let mut mime = None;
    for (key, value) in entry {
        match key.as_str() {
            "src" | "file" | "url" | "video_url" | "videoUrl" | "source" => {
                let next = value.as_str()?;
                if file.replace(next).is_some_and(|previous| previous != next) { return None; }
            }
            "label" | "quality" | "resolution" | "name" => label = label.or_else(||value.as_str()),
            "type" | "mime" | "mime_type" | "mimeType" => mime = Some(value.as_str()?),
            "premium" | "is_premium" | "isPremium" | "vip" if value.as_bool() == Some(false) => {}
            _ => return None,
        }
    }
    Some((file?, mime, label))
}

pub(super) fn selected(page:&str, html:&str, links:&mut Links) -> Result<()> {
    let mut list = Candidates {links, emitted:BTreeSet::new(), players:BTreeSet::new()};
    list.inline(page,html)?;
    list.static_choices(page,html)?;
    if list.emitted.is_empty() && list.players.len() == 1 {
        let player = list.players.pop_first().ok_or(Failure::Unavailable)?;
        let body = web::fetch::<Anime3rb>(&player)?;
        list.inline(&player,&body)?;
        list.static_choices(&player,&body)?;
    }
    if list.emitted.is_empty() { return Err(Failure::Unavailable); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn explicit_public_array_only() {
        let rows = published(r#"var video_sources = [{"src":"a.mp4","label":"720p","vip":false}];"#)
            .expect("literal sources");
        assert_eq!(fields(&rows[0]),Some(("a.mp4",None,Some("720p"))));
        assert!(fields(&json!({"file":"a.mp4","isPremium":true})).is_none());
        assert!(fields(&json!({"file":"a.mp4","license":"protected"})).is_none());
        assert!(fields(&json!({"src":"a.mp4","file":"b.mp4"})).is_none());
        assert!(published("let sources = render()").is_none());
    }

    #[test]
    fn downloads_and_unreviewed_players_stay_excluded() {
        for raw in ["https://media.example.org/download/2.mp4",
                    "https://media.example.org/a.mp4?exp=123",
                    "https://video.vid3rb.com/video/2.mp4"] {
            assert!(clear(raw).is_none());
        }
        assert!(same_site("https://anime3rb.com/episode/7").is_none());
        assert!(same_site("https://anime3rb.com.example.org/player/7").is_none());
        assert!(same_site("https://anime3rb.com/player/7").is_some());
    }
}
