// SPDX-License-Identifier: Apache-2.0
//! Optional, selected-provider-only public GETs. No navigation state is
//! stored in catalog keys. The host still enforces the reviewed grant.
use super::{PUBLIC_MEDIA, Result, Web, add_control, fetch, field, html5_bound, path, route, rows};
use crate::episode;
use omnira_source_sdk::{
    capabilities::{Failure, Feature},
    content::{Page, Request},
    templates::{media::Edition, playback::Links},
};
use std::collections::BTreeSet;

pub const FEATURE: Feature = Feature::new("host.playback_steps", 1);
pub type Handler = fn(&Request, Edition<'_>, &str, &mut Pages) -> Result<Page>;

const LIMIT: usize = 4;

pub(super) fn dispatch<T: Web>(
    req: &Request,
    handle: &str,
    edition: Edition<'_>,
    target: &str,
) -> Result<Page> {
    let handler = T::STEPS.ok_or(Failure::Permission)?;
    if !FEATURE.supported()
        || !T::needs_steps(target)
        || req.cursor.is_some()
        || req.playback_links()? != Some(handle)
    {
        return Err(Failure::Permission);
    }
    let mut pages = Pages {
        target: target.to_owned(),
        seen: BTreeSet::new(),
        stopped: false,
        accepts: T::step_path,
        read: |path| fetch::<T>(&format!("{}/{path}", T::BASE)),
    };
    handler(req, edition, target, &mut pages)
}

// Ordinary pages can use a public video ID. Numeric player tabs are
// accepted separately, only after loading the same selected item.
fn public(path: &str) -> bool {
    if route(path).is_ok() {
        return true;
    }
    path.split_once(".php?vid=").is_some_and(|(script, id)| {
        !script.is_empty()
            && script.bytes().all(|c| c.is_ascii_alphanumeric())
            && route(script).is_ok()
            && (1..=64).contains(&id.len())
            && id.bytes().all(|c| c.is_ascii_alphanumeric())
    })
}

pub struct Pages {
    target: String,
    seen: BTreeSet<String>,
    stopped: bool,
    accepts: fn(&str, &str) -> bool,
    read: fn(&str) -> Result<String>,
}

pub fn player_tab(query: &str) -> bool {
    query.split_once('=').is_some_and(|(key, number)| {
        matches!(key, "player" | "server" | "tab")
            && (1..=4).contains(&number.len())
            && number.bytes().all(|b| b.is_ascii_digit())
    })
}

impl Pages {
    pub fn remaining(&self) -> usize {
        if self.stopped {
            0
        } else {
            LIMIT.saturating_sub(self.seen.len())
        }
    }

    pub fn get(&mut self, path: &str) -> Result<String> {
        let tab = path.split_once('?').is_some_and(|(base, query)| {
            base == self.target && self.seen.contains(base) && player_tab(query)
        });
        if self.remaining() == 0
            || !(public(path) || tab)
            || !(self.accepts)(&self.target, path)
            || !self.seen.insert(path.to_owned())
        {
            return Err(Failure::Permission);
        }
        let result = (self.read)(path);
        if let Err(error) = &result {
            self.stopped = !missing(error);
        }
        result
    }
}

/// An absent/malformed public sibling can be skipped. Never continue on
/// redirects, challenges, authentication, rate limits or grant failures.
pub fn missing(error: &Failure) -> bool {
    matches!(
        error,
        Failure::Removed | Failure::Unavailable | Failure::InvalidResponse
    )
}

fn quality_path<'a, T: Web>(href: &'a str, current: &str) -> Option<&'a str> {
    let next = path::<T>(href)?;
    (next != current && route(next).is_ok() && T::step_path(current, next)).then_some(next)
}

/// The first GET is the selected item. Read at most three distinct, visible
/// quality links in document order and merge only compatible player rows.
pub fn qualities<T: Web>(
    pages: &mut Pages,
    target: &str,
    selector: &str,
    links: &mut Links,
) -> Result<()> {
    let body = pages.get(target)?;
    let safe = format!(
        "{selector}{PUBLIC_MEDIA}:not([onclick]):not([disabled]):not([aria-hidden=true])\
         :not([data-token]):not([data-auth]):not([data-referrer]):not([data-locked])"
    );
    let choices = rows(&body, &safe, &[("", "href"), ("", ""), ("", "title")], 32)?;
    let mut scope = episode::explicit(
        target
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(""),
    )
    .ok_or(Failure::Stale)?;
    let mut tracks = Vec::new();
    for row in choices {
        if pages.remaining() == 0 {
            break;
        }
        let Some(next) = field(&row, 0).and_then(|href| quality_path::<T>(href, target)) else {
            continue;
        };
        if pages.seen.contains(next) {
            continue;
        }
        let labels = [
            field(&row, 1),
            field(&row, 2),
            next.trim_end_matches('/').rsplit('/').next(),
        ];
        if !labels
            .iter()
            .flatten()
            .all(|value| crate::players::public_hint(value))
        {
            continue;
        }
        let Some(bound) = labels
            .into_iter()
            .flatten()
            .try_fold(scope, episode::include)
        else {
            continue;
        };
        let player = match pages.get(next) {
            Ok(player) => player,
            Err(error) if missing(&error) => continue,
            Err(error) => return Err(error),
        };
        let url = format!("{}/{next}", T::BASE);
        let (observed, group) = match html5_bound(&url, &player, T::NAME, T::PLAYER, bound) {
            Ok(value) => value,
            Err(Failure::Stale | Failure::InvalidResponse | Failure::Unavailable) => continue,
            Err(error) => return Err(error),
        };
        if !group.iter().any(|track| track.kind == "video") {
            continue;
        }
        scope = observed;
        for track in group {
            add_control(&mut tracks, track);
        }
    }
    if tracks.is_empty() {
        return Err(Failure::Unavailable);
    }
    // Reserve room for later videos even when the first player has many captions.
    tracks.sort_by_key(|track| track.kind != "video");
    for track in tracks.into_iter().take(64) {
        links.add(track)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selected() -> Pages {
        Pages {
            target: "episode/a".to_owned(),
            seen: BTreeSet::new(),
            stopped: false,
            accepts: |target, path| path == target || path.starts_with("quality/"),
            read: |path| match path {
                "quality/missing" => Err(Failure::Removed),
                "quality/blocked" => Err(Failure::Verification),
                _ => Ok(path.to_owned()),
            },
        }
    }

    #[test]
    fn first_page_and_failed_public_gets_count_toward_four() {
        let mut pages = selected();
        assert!(pages.get("episode/b").is_err());
        assert!(pages.get("episode/a").is_ok());
        assert!(pages.get("episode/a").is_err());
        assert!(matches!(
            pages.get("quality/missing"),
            Err(Failure::Removed)
        ));
        assert_eq!(pages.remaining(), 2);
        assert!(pages.get("quality/low").is_ok());
        assert!(pages.get("quality/high").is_ok());
        assert!(pages.get("quality/extra").is_err());
    }

    #[test]
    fn numeric_tabs_require_an_opted_in_guest_and_a_prior_read_of_the_exact_item() {
        let mut pages = selected();
        assert!(pages.get("episode/a").is_ok());
        assert!(pages.get("episode/a?player=2").is_err());
        let mut pages = selected();
        pages.accepts = |_, _| true;
        assert!(pages.get("episode/a?player=2").is_err());
        assert!(pages.get("episode/a").is_ok());
        for bad in [
            "episode/b?player=2",
            "episode/a?player=22&to=1",
            "episode/a?tab=12345",
            "episode/a?server=1#end",
            "episode/a?file=4",
        ] {
            assert!(pages.get(bad).is_err());
        }
        assert!(pages.get("episode/a?player=2").is_ok());
        assert!(pages.get("episode/a?player=2").is_err());
        assert!(pages.get("episode/a?server=3").is_ok());
        assert!(pages.get("episode/a?tab=4").is_ok());
        assert_eq!(pages.remaining(), 0);
    }

    #[test]
    fn protected_stop_is_terminal_and_navigation_is_never_a_step() {
        for path in [
            "//other.invalid/a",
            "https://other.invalid/b",
            "admin/login",
            "a/../b",
            "a%2fb",
            "a?key=1",
            "play.php?vid=x&more=1",
            "play.php?vid=x#y",
        ] {
            assert!(!public(path));
        }
        assert!(public("play.php?vid=Ab1"));
        let mut pages = selected();
        assert!(matches!(
            pages.get("quality/blocked"),
            Err(Failure::Verification)
        ));
        assert_eq!(pages.remaining(), 0);
        assert!(pages.get("quality/low").is_err());
    }
}
