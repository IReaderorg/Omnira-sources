// SPDX-License-Identifier: GPL-3.0-or-later
//! CineStream 13903aa1 invokeMovies4u + invokeUhdmovies (literal public
//! controls only). Additional Movies4u layout from JustPlaySites@78d90157.
//! External file pages are proposals. Never follow a wrapper as this site.
use super::super::{film::Choices, get};
use super::{
    Failure, ImdbTarget, Links, Row, Scope, Site, direct, heading, imdb, normalized, preview, rows,
    split_title, steps,
};
use omnira_source_sdk::simple::encode_query_component;
use serde_json::json;

pub(super) const MOVIES4U: Site = Site {
    key: "movies4u",
    name: "Movies4u",
    origin: "https://new6.movies4u.garden",
};
pub(super) const UHD: Site = Site {
    key: "uhdmovies",
    name: "UHDMovies",
    origin: "https://uhdmovies.my",
};

fn plain(label: &str) -> bool {
    label.len() <= 512
        && !preview(label)
        && !direct::excluded(label)
        && !label
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| {
                matches!(
                    word.to_ascii_lowercase().as_str(),
                    "batch"
                        | "zip"
                        | "pack"
                        | "combined"
                        | "premium"
                        | "login"
                        | "private"
                        | "locked"
                )
            })
}

fn matched(
    site: Site,
    title: &str,
    target: &ImdbTarget<'_>,
    list: &[Row],
) -> Result<String, Failure> {
    let (name, _) = split_title(title).ok_or(Failure::Permission)?;
    let requested = normalized(name).ok_or(Failure::Permission)?;
    let mut selected = None;
    for row in list {
        let [Some(link), text] = row.as_slice() else {
            continue;
        };
        if site == MOVIES4U {
            let Some(text) = text.as_deref().filter(|t| plain(t)) else {
                continue;
            };
            let label = normalized(text);
            let exact_season = target.episode.is_some_and(|(season, _)| {
                label.as_ref() == Some(&format!("{requested} season {season}"))
            });
            if label.as_ref() != Some(&requested)
                && !exact_season
                && heading(title, text, target.episode).is_none()
                && heading(title, text, None).is_none()
            {
                continue;
            }
        }
        let page = steps::landing(site, link)?;
        if selected.as_ref().is_some_and(|old| old != &page) {
            return Err(Failure::Unavailable);
        }
        selected = Some(page);
    }
    selected.ok_or(Failure::Unavailable)
}

fn drive_choices(items: &[Row], target: &ImdbTarget<'_>, year: &str) -> Result<Choices, Failure> {
    let mut picks = Choices::default();
    let mut active = None;
    for row in items {
        let [href, label, child] = row.as_slice() else {
            continue;
        };
        let text = label.as_deref().unwrap_or_default();
        let Some(url) = href else {
            // A paragraph containing the button must not overwrite its heading.
            if child.is_some() {
                continue;
            }
            let matches = if let Some((season, _)) = target.episode {
                steps::matches_season(text, season)
            } else {
                Scope::Film.permits(text, "")
                    && text
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .any(|n| n == year)
            };
            active = (plain(text) && matches).then_some(text);
            continue;
        };
        let Some(group) = active else { continue };
        let allowed = if let Some((s, e)) = target.episode {
            Scope::Season(s, e).permits(text, "") && Scope::Episode(s, e).permits(text, url)
        } else {
            text.to_ascii_lowercase().contains("download") && Scope::Film.permits(text, url)
        };
        if !allowed || !plain(text) {
            continue;
        }
        // A scripted redirect, DriveSeed or another service without a
        // literal installed origin must not inherit this item's authority.
        let Some(track) = crate::csx_file_players::proposed(url) else {
            continue;
        };
        if track.label != "DriveLeech" {
            continue;
        }
        let (lang, edition) = direct::audio(group);
        picks.offer(
            track,
            &[&json!({"quality":group, "lang":lang, "edition":edition})],
        );
    }
    picks.finish(false)
}

fn destinations(items: &[Row], slot: Option<(u32, u32)>) -> Result<Vec<(String, String)>, Failure> {
    let mut pages = Vec::new();
    let mut foreign = false;
    let mut active = slot.is_none().then_some("");
    for row in items {
        let [href, label, ..] = row.as_slice() else {
            continue;
        };
        let text = label.as_deref().unwrap_or_default();
        if href.is_none() {
            active = slot
                .filter(|(s, _)| steps::matches_season(text, *s))
                .map(|_| text)
                .filter(|v| plain(v));
            continue;
        }
        let (Some(href), Some(heading)) = (href, active) else {
            continue;
        };
        let scope = slot.map_or(Scope::Film, |(s, _)| Scope::Episode(s, u32::MAX));
        // These are season-index navigation controls, never episode
        // renditions. The selected page must still identify one episode.
        let index_label = slot.is_some() && text.trim().eq_ignore_ascii_case("episode list");
        let index_path = slot.is_some()
            && href
                .strip_prefix(MOVIES4U.origin)
                .unwrap_or(href)
                .trim_end_matches('/')
                == "/episodes";
        if !plain(text)
            || !scope.permits(
                if index_label { "" } else { text },
                if index_path { "" } else { href },
            )
        {
            continue;
        }
        let hint = steps::quality(text)
            .or_else(|| steps::quality(heading))
            .unwrap_or_default();
        steps::add_page(MOVIES4U, href, hint, &mut pages, &mut foreign);
    }
    if pages.is_empty() && foreign {
        return Err(Failure::Permission);
    }
    Ok(pages)
}

fn buttons(items: Vec<Row>, slot: Option<(u32, u32)>, hint: &str) -> Vec<Row> {
    let mut selected = slot.is_none();
    let mut heading = String::new();
    let mut out = Vec::new();
    for mut row in items {
        let [href, label, ..] = row.as_mut_slice() else {
            continue;
        };
        let text = label.as_deref().unwrap_or_default();
        if href.is_none() {
            selected = plain(text)
                && slot.map_or_else(
                    || Scope::Film.permits(text, ""),
                    |(s, e)| {
                        // JustPlay explicitly recognizes a single "Episodes: N"
                        // heading. A range or pack still fails the normal guard.
                        let lower = text.trim().to_ascii_lowercase();
                        let single = lower
                            .strip_prefix("episodes:")
                            .and_then(|v| super::coordinate(v.trim()))
                            == Some(e);
                        single || Scope::Season(s, e).permits(text, "")
                    },
                );
            heading = if selected {
                text.to_owned()
            } else {
                String::new()
            };
            continue;
        }
        if !selected || !plain(text) {
            continue;
        }
        let quality = steps::quality(text)
            .or_else(|| steps::quality(&heading))
            .unwrap_or(hint);
        let (lang, edition) = direct::audio(&heading);
        let mut name = format!("{text} {quality}");
        if let Some(meta) = edition.filter(|_| lang.is_none()) {
            name.push(' ');
            name.push_str(meta);
        }
        *label = Some(name);
        out.push(row);
    }
    out
}

fn controls(body: &str, film: bool) -> Result<Vec<Row>, Failure> {
    let selector = if film {
        format!(
            "h2, h3, h4, h5, div.downloads-btns-div a.btn{}",
            steps::CLEAR
        )
    } else {
        format!(
            "h5:not([href]), h5 + div.downloads-btns-div a.btn{}",
            steps::CLEAR
        )
    };
    steps::links_from(body, &selector)
}

pub(super) fn resolve(
    site: Site,
    kind: &str,
    target: &ImdbTarget<'_>,
    title: &str,
    links: &mut Links,
) -> Result<Choices, Failure> {
    let (name, year) = split_title(title).ok_or(Failure::Permission)?;
    if !plain(title)
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control)
        || !name.chars().any(char::is_alphanumeric)
        || title.len() > 256
    {
        return Err(Failure::Permission);
    }
    let (search, selector) = if site == UHD {
        let query = encode_query_component(&format!("{name} {year}"));
        (
            format!("{}/search/{query}", site.origin),
            "article div.entry-image a",
        )
    } else if site == MOVIES4U && crate::STEPS.supported() {
        let query = match target.episode {
            Some((s, _)) => format!("{name} season {s}"),
            None => format!("{name} {year}"),
        };
        let query = encode_query_component(&query).replace("%20", "+");
        (format!("{}/?s={query}", site.origin), "article h3 a")
    } else {
        return Err(Failure::Unsupported);
    };
    let list = rows(
        &get(&search)?,
        &format!("{selector}{}", steps::CLEAR),
        &[("", "href"), ("", "")],
    )?;
    let article = matched(site, title, target, &list)?;
    let body = get(&article)?;
    imdb(
        target.imdb,
        &rows(&body, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?,
    )?;
    if site == UHD {
        let selector = format!(
            "div.entry-content p, div.entry-content p + * a{}",
            steps::CLEAR
        );
        let items = rows(
            &body,
            &selector,
            &[("", "href"), ("", ""), ("a[href]", "href")],
        )?;
        return drive_choices(&items, target, year);
    }
    let selector = if target.episode.is_some() {
        // Keep one copy of the eligibility guard under the host's 512-byte
        // selector limit, preserving DOM order across all four heading levels.
        let heading = ":is(h2,h3,h4,h5)";
        format!(
            "{heading}:not([href]), {heading} + div.downloads-btns-div a.btn{}",
            steps::CLEAR
        )
    } else {
        format!("div.download-links-div a.btn{}", steps::CLEAR)
    };
    let landings = steps::links_from(&body, &selector)?;
    let mut files = Vec::new();
    let mut error = Failure::Unavailable;
    if target.episode.is_none() {
        files = buttons(controls(&body, true)?, None, "");
    }
    let pages = match destinations(&landings, target.episode) {
        Ok(pages) => pages,
        Err(Failure::Permission) if !files.is_empty() => vec![],
        Err(e) => return Err(e),
    };
    for (url, hint) in pages.into_iter().filter(|(url, _)| *url != article).take(2) {
        let page = match get(&url) {
            Ok(page) => page,
            Err(e @ (Failure::Removed | Failure::Unavailable)) => {
                error = e;
                continue;
            }
            Err(e) => return Err(e),
        };
        files.extend(buttons(
            controls(&page, target.episode.is_none())?,
            target.episode,
            &hint,
        ));
    }
    if files.is_empty() {
        return Err(error);
    }
    let scope = target
        .episode
        .map_or(Scope::Film, |(s, e)| Scope::Episode(s, e));
    direct::routed(site, kind, scope, &files, links)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(text: &str) -> Row {
        vec![None, Some(text.into()), None, None]
    }
    fn button(url: &str, text: &str) -> Row {
        vec![Some(url.into()), Some(text.into()), None, None]
    }

    #[test]
    fn only_explicit_episode_controls_under_the_right_season() {
        let episode = Some((2, 3));
        let pages = destinations(
            &[
                head("Season 02 1080p"),
                button("/episodes/", "Watch"),
                button("/episode-8/", "Episode list"),
                button("/episodes/", "Episodes 3-9"),
                head("Season 20"),
                button("/wrong/", "Watch"),
                head("Season 2 pack"),
                button("/pack/", "Watch"),
            ],
            episode,
        )
        .unwrap();
        assert_eq!(
            pages,
            [(format!("{}/episodes/", MOVIES4U.origin), "1080p".to_owned())]
        );
        let picks = buttons(
            vec![
                button("/no-heading/", "Episode 3"),
                head("Episodes: 3"),
                button("/right/", "Hindi Dubbed"),
                head("Episode 3-5"),
                button("/pack/", "Wrong"),
                head("Episode 30"),
                button("/wrong/", "Wrong"),
            ],
            episode,
            "1080p",
        );
        assert_eq!(picks.len(), 1);
        assert_eq!(picks[0][1].as_deref(), Some("Hindi Dubbed 1080p"));
    }

    #[test]
    fn original_public_drive_page_only_and_no_script_or_host_rewrite() {
        let title = ImdbTarget::parse("tt9100201:2:3").unwrap();
        let choices = drive_choices(
            &[
                vec![None, Some("Season 2 720p".into()), None],
                vec![
                    Some("https://driveleech.net/file/Test03".into()),
                    Some("Episode 3".into()),
                    None,
                ],
                vec![
                    Some("https://driveleech.net/file/Test30".into()),
                    Some("Episode 30".into()),
                    None,
                ],
                vec![
                    Some("https://driveleech.net/file/Test03?id=1".into()),
                    Some("Episode 3".into()),
                    None,
                ],
                vec![
                    Some("https://driveleech.net.example.org/file/Test03".into()),
                    Some("Episode 3".into()),
                    None,
                ],
            ],
            &title,
            "2021",
        )
        .unwrap();
        assert_eq!(choices.tracks.len(), 1);
        assert_eq!(
            choices.tracks[0].deferred_key.as_deref(),
            Some("extract/host/driveleech.net/csx1.file.Test03")
        );
    }
}
