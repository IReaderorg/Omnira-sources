// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared by the source and the independently installed MeineCloud extractor.
//! The selection carries a public relay key, never a URL or a request header.
use film_controls::{coordinate::excluded, services::public_player_for};
use omnira_regional_video::{episode, media, routing, web::Result};
use omnira_source_sdk::{capabilities::Failure, content::Track, templates::media::Edition};

pub const ID: &str = "org.omnira.de.meinecloud";
pub const ORIGIN: &str = "https://meinecloud.click";
pub const NAME: &str = "MeineCloud";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Film,
    Episode(u32, u32),
}

impl Part {
    pub fn edition(self) -> Edition<'static> {
        match self {
            Self::Film => Edition::movie(),
            Self::Episode(..) => Edition::series(),
        }
    }

    fn accepts(self, text: &str) -> bool {
        if text.len() > 256 || excluded(text) {
            return false;
        }
        match self {
            Self::Film => episode::explicit(text) == Some((None, None)),
            Self::Episode(s, e) => episode::agrees((Some(s), Some(e)), &[text]),
        }
    }

    pub fn relay(self, url: &str) -> Option<Track> {
        let route = routing::relay_link(ORIGIN, url)?;
        if !self.accepts(route.rsplit('.').next()?) {
            return None;
        }
        let asset = match self {
            Self::Film => format!("m.{route}"),
            Self::Episode(s, e) => format!("s.{s}.{e}.{route}"),
        };
        let mut track = Track::extracted(&format!("mc-{asset}"), "video", NAME, ID, &asset).ok()?;
        track.server = Some(NAME.into());
        track.seekable = true;
        Some(track)
    }

    pub fn page(key: &str) -> Result<(Self, String)> {
        fn number(s: &str) -> Result<u32> {
            s.parse::<u32>()
                .ok()
                .filter(|n| (1..=999_999).contains(n) && n.to_string() == s)
                .ok_or(Failure::Permission)
        }
        let (part, route) = if let Some(route) = key.strip_prefix("m.") {
            (Self::Film, route)
        } else {
            let rest = key.strip_prefix("s.").ok_or(Failure::Permission)?;
            let (s, rest) = rest.split_once('.').ok_or(Failure::Permission)?;
            let (e, route) = rest.split_once('.').ok_or(Failure::Permission)?;
            (Self::Episode(number(s)?, number(e)?), route)
        };
        let url = routing::relay_page(ORIGIN, route)?;
        if !part.accepts(route.rsplit('.').next().ok_or(Failure::Permission)?) {
            return Err(Failure::Permission);
        }
        Ok((part, url))
    }

    /// The source may offer a relay. A relay may only offer a final player.
    pub fn offer(self, choices: &mut Vec<Track>, hint: &str, url: &str) {
        if let Some(track) = self.relay(url) {
            self.add(choices, hint, track);
        } else {
            self.offer_player(choices, hint, url);
        }
    }

    pub fn offer_player(self, choices: &mut Vec<Track>, hint: &str, url: &str) {
        if url.len() > 512 || url.contains(['?', '#', '\\']) || excluded(url) {
            return;
        }
        if let Some(track) = public_player_for(url, self.edition())
            && self.accepts(url.rsplit('/').next().unwrap_or_default())
        {
            self.add(choices, hint, track);
        }
    }

    fn add(self, choices: &mut Vec<Track>, hint: &str, mut track: Track) {
        if choices.len() >= 16
            || !self.accepts(hint)
            || choices
                .iter()
                .any(|c| c.deferred_key == track.deferred_key || c.key == track.key)
        {
            return;
        }
        media::describe_choice(&mut track, hint, "Multi Audio");
        let label = track.label.clone();
        let mut ordinal = 1;
        while choices.iter().any(|c| c.label == track.label) {
            ordinal += 1;
            track.label = format!("{label} {ordinal}");
        }
        choices.push(track);
    }
}
