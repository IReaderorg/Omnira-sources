// SPDX-License-Identifier: Apache-2.0
use crate::{LAYOUT, Registration, arabic, sites, watch::Layout};
use omnira_regional_video::web::{self, Result, Web};
use omnira_source_sdk::{
    content::{Page, Request},
    templates::media::Edition,
};

fn permitted(href: &str) -> bool {
    let Some((site, _)) = href
        .strip_prefix("https://")
        .and_then(|v| v.split_once('/'))
    else {
        return false;
    };
    if href.contains(['@', '?', '#', '\\', '%']) || site.contains(':') {
        return false;
    }
    let site = site.to_ascii_lowercase();
    ![
        "ok.ru",
        "vk.com",
        "vkvideo.ru",
        "youtube.com",
        "youtu.be",
        "liiivideo.com",
    ]
    .iter()
    .any(|host| site == *host || site.ends_with(&format!(".{host}")))
        && !["71stream", "ult4vid"]
            .iter()
            .any(|marker| site.contains(*marker))
}

pub(super) fn load(req: &Request, edition: Edition<'_>, vid: &str) -> Result<Page> {
    let url = format!("{}/play.php?vid={vid}", Registration::BASE);
    let body = web::fetch::<Registration>(&url)?;
    let selector = if LAYOUT == Layout::Viola {
        "li[data-embed]"
    } else {
        "ul.list_servers li[data-embed]"
    };
    let visible = format!(
        "{selector}{}:not([data-premium]):not(.locked)",
        arabic::PUBLIC
    );
    let iframe = format!(
        "iframe[src]{}:not([srcdoc]):not([data-premium])",
        arabic::PUBLIC
    );
    let mut offers = Vec::new();
    for row in web::rows(
        &body,
        &visible,
        &[("", "data-embed"), ("strong", ""), ("", "")],
        16,
    )? {
        let name = web::field(&row, 1).or_else(|| web::field(&row, 2));
        if name.is_some_and(arabic::blocked) {
            continue;
        }
        let Some(fragment) = web::field(&row, 0).filter(|v| v.len() <= 2048) else {
            continue;
        };
        if !fragment.starts_with("<iframe ") || fragment.to_ascii_lowercase().contains("<script") {
            continue;
        }
        let frames = web::rows(fragment, &iframe, &[("", "src")], 2)?;
        let [frame] = frames.as_slice() else { continue };
        let Some(raw) = web::field(frame, 0) else {
            continue;
        };
        let link = if raw.starts_with("//") {
            format!("https:{raw}")
        } else {
            raw.to_owned()
        };
        if !permitted(&link) {
            continue;
        }
        offers.push(vec![Some(link), name.map(str::to_owned)]);
    }
    sites::registered(req, edition, &url, offers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripted_and_account_bound_player_lanes_need_another_contract() {
        assert!(permitted("https://vidoza.net/embed-Example01.html"));
        for url in [
            "https://ok.ru/video/1",
            "https://player.vk.com/page",
            "https://www.youtube.com/embed/1",
            "https://media.example.org/file.mp4?q=2",
        ] {
            assert!(!permitted(url));
        }
    }
}
