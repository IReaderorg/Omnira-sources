// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{coordinate::excluded, frames::Frames};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::BTreeMap;

mod bonus;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
struct Season {
    extended: bool,
    n: u32,
}

fn season(value: &str) -> Option<Season> {
    let value = value.strip_prefix("the-office-")?;
    let (extended, n) = value
        .strip_prefix("extended-")
        .map_or((false, value), |v| (true, v));
    (n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && n != "0").then(|| Season {
        extended,
        n: u32::from(n.as_bytes()[0] - b'0'),
    })
}

fn slot(path: &str) -> Option<(Season, u32)> {
    let name = path
        .strip_suffix('/')
        .unwrap_or(path)
        .strip_prefix("episode/")?;
    let (prefix, episode) = name.rsplit_once('x')?;
    let number = episode.parse::<u32>().ok()?;
    if !(1..=999_999).contains(&number) || number.to_string() != episode {
        return None;
    }
    Some((season(prefix)?, number))
}

fn cards(url: &str, query: Option<&str>, n: u32) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut page = web::catalog::<Registration>(
        &body,
        "ul.post-lst li article",
        &[("a.lnk-blk", "href"), ("h2", ""), ("img", "src")],
        false,
    )?;
    let more = !rows(&body, "a.next.page-numbers", &[("", "href")], 16)?.is_empty();
    page.books.retain(|book| !excluded(&book.title));
    if let Some(text) = query {
        let q = text.to_lowercase();
        page.books.retain(|book| {
            book.title.to_lowercase().contains(&q)
                || web::path::<Registration>(&book.key)
                    .is_some_and(|p| p.replace('-', " ").to_ascii_lowercase().contains(&q))
        });
        bonus::include(&mut page, &q, n);
    }
    page.has_next_page = more && n < 1000;
    Ok(page)
}

fn part(path: &str, title: &str) -> Option<Episode> {
    if excluded(title) {
        return None;
    }
    if bonus::known(path) {
        return Some(Episode {
            target: path.to_owned(),
            number: None,
            season: None,
            title: title.to_owned(),
        });
    }
    let (s, number) = slot(path)?;
    let label = if s.extended {
        format!("Season {} (Extended)", s.n)
    } else {
        format!("Season {}", s.n)
    };
    Some(Episode {
        target: path.to_owned(),
        number: Some(number),
        season: Some((s.n, label)),
        title: title.to_owned(),
    })
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.en.iwatchoffice";
    const KEY: &'static str = "iwatchoffice";
    const BASE: &'static str = "https://iwatchtheoffice.cc";
    const LANG: &'static str = "en";
    const NAME: &'static str = "IWatchOffice";
    const INFO: &'static str =
        "Browse standard and extended seasons. Search the public episode pages by title.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("episodes", "Episodes"),
        ("the-office-1", "Season 1"),
        ("the-office-2", "Season 2"),
        ("the-office-3", "Season 3"),
        ("the-office-4", "Season 4"),
        ("the-office-5", "Season 5"),
        ("the-office-6", "Season 6"),
        ("the-office-7", "Season 7"),
        ("the-office-8", "Season 8"),
        ("the-office-9", "Season 9"),
        ("the-office-extended-1", "Season 1 (Extended)"),
        ("the-office-extended-2", "Season 2 (Extended)"),
        ("the-office-extended-3", "Season 3 (Extended)"),
        ("the-office-extended-4", "Season 4 (Extended)"),
        ("the-office-extended-5", "Season 5 (Extended)"),
        ("the-office-extended-6", "Season 6 (Extended)"),
        ("the-office-extended-7", "Season 7 (Extended)"),
        ("the-office-extended-8", "Season 8 (Extended)"),
        ("the-office-extended-9", "Season 9 (Extended)"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let mut url = match section {
            "episodes" => format!("{}/episodes", Self::BASE),
            item if season(item).is_some() => format!("{}/season/{item}", Self::BASE),
            _ => return Err(Failure::Permission),
        };
        if n > 1 {
            url.push_str(&format!("/page/{n}/"));
        }
        cards(&url, None, n)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        // Filter the actual provider index; no additional GitHub grant.
        let mut url = format!("{}/episodes", Self::BASE);
        if n > 1 {
            url.push_str(&format!("/page/{n}/"));
        }
        cards(&url, Some(query), n)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let path = web::route(path)?.trim_end_matches('/');
        if Self::playable(path) || path.strip_prefix("season/").and_then(season).is_some() {
            Ok("series")
        } else {
            Err(Failure::Permission)
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                ("article.post-single-video div.description", ""),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let title = Self::details(path, body)?.title;
        if let Some(episode) = part(path, &title) {
            return Ok(vec![episode]);
        }
        let group = path
            .trim_end_matches('/')
            .strip_prefix("season/")
            .and_then(season)
            .ok_or(Failure::Permission)?;
        let mut indexed = BTreeMap::new();
        for row in rows(
            body,
            "ul#episode_by_temp li",
            &[("a.lnk-blk", "href"), ("h2", "")],
            512,
        )? {
            let Some(url) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            let Some((actual, number)) = slot(url) else {
                continue;
            };
            if actual != group {
                continue;
            }
            let Some(item) = field(&row, 1).and_then(|label| part(url, label)) else {
                continue;
            };
            if let Some(prev) = indexed.insert(number, item)
                && prev.target != url
            {
                return Err(Failure::Stale);
            }
        }
        Ok(indexed.into_values().collect())
    }

    fn playable(path: &str) -> bool {
        slot(path).is_some() || bonus::known(path)
    }

    fn selection(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        if edition.work_kind != "series" || !Self::playable(path) {
            return Err(Failure::Permission);
        }
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let title = Self::details(path, &body)?.title;
        part(path, &title).ok_or(Failure::Unavailable)?;
        for row in rows(&body, "link[rel=canonical]", &[("", "href")], 4)? {
            let local = field(&row, 0)
                .and_then(web::path::<Self>)
                .ok_or(Failure::Stale)?;
            if local.trim_end_matches('/') != path.trim_end_matches('/') {
                return Err(Failure::Stale);
            }
        }
        let mut choices = Frames::default();
        for row in rows(
            &body,
            &selection_selector(),
            &[
                ("", "data-src"),
                ("", "src"),
                ("", "title"),
                ("", "aria-label"),
            ],
            64,
        )? {
            let Some(url) = field(&row, 0).or_else(|| field(&row, 1)) else {
                continue;
            };
            let hint = field(&row, 2).or_else(|| field(&row, 3)).unwrap_or("");
            choices.push(url, hint, "series");
        }
        choices.selected(req, edition, Self::NAME)
    }
}

fn selection_selector() -> String {
    let open = ":not(.locked,[data-premium],[data-locked],.trailer)";
    let guarded_parent = ":not([onclick],[hidden],[data-drm],[data-license],[data-key],[data-cookie],[data-referer],[data-headers],[data-encrypted],[aria-disabled=true])";
    let guarded_frame = ":not([srcdoc],[onclick],[hidden],[download],[data-drm],[data-license],[data-key],[data-cookie],[data-referer],[data-headers],[data-encrypted],[aria-disabled=true],[rel=sponsored],.ad,.locked,[data-premium],[data-locked],.trailer)";
    format!("aside#aa-options{open} div.video{open}{guarded_parent} iframe{guarded_frame}")
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edition_is_part_of_the_selection() {
        assert_ne!(
            slot("episode/the-office-1x3/"),
            slot("episode/the-office-extended-1x3/")
        );
        for invalid in [
            "episode/the-office-10x1/",
            "episode/the-office-extended-1x03/",
            "episode/the-office-1x1x2",
            "season/the-office-1",
            "episode/the-office-1x1/other",
        ] {
            assert!(slot(invalid).is_none());
        }
    }

    #[test]
    fn selected_player_query_fits_host_limit_and_preserves_denial_gates() {
        let selector = selection_selector();
        assert!(selector.len() <= 512, "selector must fit HTML rows limit");
        for gate in [
            ".locked",
            "[data-premium]",
            "[data-locked]",
            ".trailer",
            "[onclick]",
            "[hidden]",
            "[download]",
            "[data-cookie]",
            "[data-key]",
            "[data-referer]",
            "[data-headers]",
            "[data-drm]",
            "[data-license]",
            "[data-encrypted]",
            "[srcdoc]",
            ".ad",
            "[rel=sponsored]",
        ] {
            assert!(selector.contains(gate), "missing player denial gate {gate}");
        }
    }
}
