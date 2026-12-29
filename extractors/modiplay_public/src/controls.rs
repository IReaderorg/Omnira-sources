// SPDX-License-Identifier: GPL-3.0-or-later
//! Parse an exact literal on a visible, enabled server control. The guest
//! never evaluates JavaScript or downloads, follows or embeds that target.
use crate::{files, services};
use omnira_regional_video::{episode, media, players, web::{self, Result, field}};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use std::collections::BTreeSet;

const CONTROLS: &str = "button[onclick],a[onclick],[role=button][onclick]";
const INACTIVE: &str = concat!(
    "form [onclick],template [onclick],noscript [onclick],[hidden] [onclick],",
    "[inert] [onclick],[disabled] [onclick],[aria-hidden=true] [onclick],",
    "[aria-disabled=true] [onclick],[style*='display'] [onclick],[style*='visibility'] [onclick],",
    ".ad [onclick],.trailer [onclick],.preview [onclick],.premium [onclick],",
    ".hidden [onclick],.disabled [onclick],[data-headers] [onclick],[data-referer] [onclick]"
);
const RESTRICTED: &str = concat!(
    "[onclick][hidden],[onclick][inert],[onclick][disabled],[onclick][data-drm],",
    "[onclick][data-encrypted],[onclick][data-token],[onclick][data-cookie],",
    "[onclick][data-license],[onclick][data-key],[onclick][data-headers],[onclick][data-referer],",
    "[onclick][data-auth],[onclick][data-password],[onclick][data-premium],[onclick][data-private],",
    "[onclick][data-protected],[onclick][form],[onclick][formaction],[onclick][download]"
);
const PROTECTED: &str = concat!(
    "[onclick][style*='display'],[onclick][style*='visibility'],[onclick].hidden,[onclick].ad,",
    "[onclick].disabled,[onclick].premium,[onclick].trailer,[onclick].preview,",
    "[data-drm] [onclick],[data-license] [onclick],[data-cookie] [onclick],",
    "[data-token] [onclick],[data-key] [onclick],[data-encrypted] [onclick],",
    "[data-auth] [onclick],[data-password] [onclick],[data-protected] [onclick]"
);
const _: () = assert!(INACTIVE.len() <= 512 && RESTRICTED.len() <= 512 && PROTECTED.len() <= 512);

fn literal(raw: &str) -> Option<&str> {
    if raw.len() > 512 {
        return None;
    }
    let raw = raw.trim();
    let call = raw.strip_suffix(';').unwrap_or(raw).trim_end();
    let value = call.strip_prefix("switchServer(")?.strip_suffix(')')?.trim();
    let quote = value.chars().next().filter(|&c| matches!(c, '\'' | '"'))?;
    let url = value.strip_prefix(quote)?.strip_suffix(quote)?;
    (url.starts_with("https://") && !url.contains(['\\', '%', '?', '#', '@', '\'', '"'])
        && !url.chars().any(|c| c.is_whitespace() || c.is_control()))
        .then_some(url)
}

fn proposal(url: &str) -> Option<Track> {
    if services::public_player_origin(url) {
        return services::public_player(url);
    }
    // GoFlix and MultiCloud belong to other plugins. Never treat an
    // unrelated registered service as part of this chain.
    if url.starts_with("https://goflix.sbs/") || files::MULTICLOUD.iter().any(|&origin| {
        url.strip_prefix(origin).is_some_and(|tail| tail.starts_with('/'))
    }) {
        return None;
    }
    files::proposed(url)
}

pub(super) fn choices(body: &str) -> Result<Vec<Track>> {
    let scope = players::page_scope(body)?;
    let mut denied = BTreeSet::new();
    for selector in [INACTIVE, RESTRICTED, PROTECTED] {
        for row in web::rows(body, selector, &[("", "onclick")], 128)? {
            if let Some(url) = field(&row, 0).and_then(literal) {
                denied.insert(url.to_owned());
            }
        }
    }
    let rows = web::rows(body, CONTROLS, &[
        ("", "onclick"), ("", "href"), ("", ""), ("", "title"),
        ("", "aria-label"), ("", "aria-disabled"), ("", "aria-hidden"),
    ], 128)?;
    let mut seen = scope;
    let mut choices = Vec::<Track>::new();
    for row in rows {
        let Some(url) = field(&row, 0).and_then(literal) else { continue };
        if denied.contains(url) || field(&row, 1).is_some_and(|href| href != "#" && href != url)
            || [5, 6].iter().any(|&i| field(&row, i).is_some_and(|v| v.eq_ignore_ascii_case("true")))
        {
            continue;
        }
        let labels = [2, 3, 4].map(|i| field(&row, i).unwrap_or_default());
        if !labels.iter().all(|text| players::public_hint(text))
            || !episode::agrees(scope, &labels)
        {
            continue;
        }
        let Some(mut track) = proposal(url) else { continue };
        // If the page has no episode heading, the first usable button
        // cannot silently select one episode out of a whole season.
        seen = labels.iter().try_fold(seen, |pos, text| episode::include(pos, text))
            .ok_or(Failure::Stale)?;
        if choices.len() < 16 && !choices.iter().any(|t| t.deferred_key == track.deferred_key) {
            media::describe_choice(&mut track, &labels.join(" "), "Multi Audio");
            choices.push(track);
        }
    }
    if choices.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(choices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_complete_literal_can_name_a_registered_item() {
        let good = "https://vidnest.io/e/River09";
        assert_eq!(literal("switchServer('https://vidnest.io/e/River09');"), Some(good));
        assert_eq!(literal(r#"switchServer( "https://vidnest.io/e/River09" )"#), Some(good));
        for denied in [
            "switchServer('https://vidnest.io/e/River09');other()",
            "switchServer('https://vidnest.io/e/River09' + value)",
            "switchServer('https://vidnest.io/e/River09', this)",
            "switchServer('http://vidnest.io/e/River09')",
            "switchServer('https://vidnest.io/e/River09?sub=en')",
            "switchServer(location.href)",
        ] {
            assert!(literal(denied).is_none());
        }
        assert!(proposal("https://rozgarlelo.modiplay.xyz/e/River09").is_none());
        assert!(proposal("https://vidnest.io.example.org/e/River09").is_none());
        let track = proposal(good).expect("registered named player");
        assert_eq!(track.deferred_key.as_deref(), Some("extract/org.omnira.en.vidnestio/player1.e.p.River09"));
        assert!(track.url.is_none() && !track.cast && !track.download);
    }
}
