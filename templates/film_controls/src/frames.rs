// SPDX-License-Identifier: GPL-3.0-or-later
//! Public embed choices only. Keep the service ID and the item shape
//! together so a route can never become a different host or a raw URL.
use crate::{coordinate::excluded, services::Service};
use omnira_regional_video::{
    media, routing,
    web::{self, Result, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::media::Edition,
};

#[path = "../../storm_players/src/reference.rs"]
mod reference;

fn service(url: &str, kind: &str) -> Option<Track> {
    if !url.starts_with("https://") || excluded(url) {
        return None;
    }
    for player in [Service::Vidoza, Service::Videzz, Service::FourShared] {
        if let Ok(track) = player.proposed(url) {
            return Some(track);
        }
    }
    for (base, name, id) in [
        (
            "https://goodstream.one",
            "Goodstream",
            "org.omnira.es.goodstream",
        ),
        ("https://sendvid.com", "Sendvid", "org.omnira.es.sendvid"),
    ] {
        if name == "Sendvid" && kind != "series" {
            continue;
        }
        let Some(key) = reference::player_key(base, url) else {
            continue;
        };
        if !key
            .split_once('.')
            .is_some_and(|(_, v)| routing::public_id(v))
        {
            continue;
        }
        let mut track = Track::extracted(&format!("{name}.{key}"), "video", name, id, &key).ok()?;
        track.server = Some(name.to_string());
        track.seekable = true;
        return Some(track);
    }
    None
}

#[derive(Default)]
pub struct Frames(Vec<Track>);

impl Frames {
    pub fn push(&mut self, url: &str, hint: &str, kind: &str) {
        if self.0.len() >= 16 || hint.len() > 512 || excluded(hint) {
            return;
        }
        let Some(mut track) = service(url, kind) else {
            return;
        };
        if self.0.iter().any(|t| t.deferred_key == track.deferred_key) {
            return;
        }
        media::describe_choice(&mut track, hint, "Multi Audio");
        let words = hint.to_ascii_lowercase();
        let words = words.split(|c: char| !c.is_alphabetic());
        let dub = (
            words.clone().any(|s| s == "latino"),
            words.clone().any(|s| s == "castellano"),
        );
        if words.clone().any(|s| matches!(s, "subtitulado" | "sub")) {
            track.edition = Some("Subtitulado".into());
        } else if !words.clone().any(|s| matches!(s, "dual" | "multi")) && dub.0 != dub.1 {
            track.language = Some(if dub.0 { "es-419" } else { "es-ES" }.into());
            track.edition = Some(if dub.0 { "Latino" } else { "Castellano" }.into());
        }
        let label = track.label.clone();
        let mut n = 1;
        while self.0.iter().any(|v| v.label == track.label) {
            n += 1;
            track.label = format!("{label} {n}");
        }
        self.0.push(track);
    }

    pub fn read(&mut self, body: &str, selector: &str, kind: &str) -> Result<()> {
        for row in rows(
            body,
            &format!("{selector}:not([srcdoc]):not(.ad){}", crate::PASSIVE),
            &[
                ("", "data-src"),
                ("", "src"),
                ("", "title"),
                ("", "aria-label"),
            ],
            64,
        )? {
            if let Some(url) = field(&row, 0).or_else(|| field(&row, 1)) {
                let hint = field(&row, 2).or_else(|| field(&row, 3)).unwrap_or("");
                self.push(url, hint, kind);
            }
        }
        Ok(())
    }

    pub fn into_tracks(self) -> Vec<Track> {
        self.0
    }

    pub fn selected(self, req: &Request, edition: Edition<'_>, title: &str) -> Result<Page> {
        if self.0.is_empty() {
            return Err(Failure::Unavailable);
        }
        routing::selected(req, edition, title, self.0)
    }
}

// A public service URL is never the input to this helper. Only a local,
// explicitly listed reference in the selected page can lead to a second GET.
pub fn local_page<'a, T: web::Web>(raw: &'a str, forbidden: &str) -> Option<&'a str> {
    if raw.starts_with("//") || (!raw.starts_with('/') && !raw.starts_with(T::BASE)) {
        return None;
    }
    let value = web::path::<T>(raw)?;
    if value == forbidden
        || excluded(value)
        || value.split('/').any(|s| {
            matches!(
                s.to_ascii_lowercase().as_str(),
                "settings"
                    | "delete"
                    | "update"
                    | "subscribe"
                    | "verify"
                    | "checkout"
                    | "invite"
                    | "admin"
                    | "profile"
                    | "reset"
                    | "feed"
                    | "comment"
                    | "payment"
                    | "join"
                    | "user"
                    | "users"
                    | "wp-json"
                    | "wp-admin"
            )
        })
    {
        return None;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retain_distinct_embed_ids_without_authorizing_their_domains() {
        let mut frames = Frames::default();
        for url in [
            "https://vidoza.net/embed-Example1.html",
            "https://vidoza.net/Example1",
            "https://vidoza.net/embed-Example2.html",
            "https://vidoza.net.evil.invalid/embed-Example1.html",
            "https://goodstream.one/embed/Clip123",
            "https://goodstream.one/embed/login",
            "https://goodstream.one/embed/Clip123?profile=x",
            "https://sendvid.com/embed/ForSeries",
        ] {
            frames.push(url, "720p", "anime");
        }
        assert_eq!(frames.0.len(), 3);
        assert!(
            frames
                .0
                .iter()
                .all(|t| t.url.is_none() && !t.cast && !t.download)
        );
        assert_ne!(frames.0[0].label, frames.0[1].label);
        assert_eq!(
            frames.0[2].deferred_key.as_deref(),
            Some("extract/org.omnira.es.goodstream/e.Clip123")
        );
    }
}
