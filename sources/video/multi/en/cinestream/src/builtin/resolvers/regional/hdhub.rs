// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1 invokeHdhub4u / getHdhub4uStreams. The public recent list
//! and fixed origin follow raghav 78d90157 HDHub4uPages / HDHub4uProvider.
//! No external search, mirror selection, redirect or user-agent override.
use super::super::{film::Choices, get};
use super::{
    Episode, Failure, ImdbTarget, Links, Row, Scope, Site, direct, heading, imdb, page_url,
    preview, rows, steps, text,
};

pub(super) const SITE: Site = Site {
    key: "hdhub4u",
    name: "HDHub4u",
    origin: "https://new19.hdhub4u.cl",
};

fn visible(value: &str) -> bool {
    value.len() <= 512
        && !preview(value)
        && !direct::excluded(value)
        && !value
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| {
                matches!(
                    word.to_ascii_lowercase().as_str(),
                    "hubcdn"
                        | "greenmountmotors"
                        | "redirect"
                        | "password"
                        | "premium"
                        | "login"
                        | "unblocked"
                        | "private"
                        | "locked"
                        | "pack"
                        | "zip"
                        | "trailer"
                        | "sample"
                        | "batch"
                        | "combined"
                        | "drm"
                        | "adult"
                )
            })
}

fn title_scope(title: &str, value: &str, slot: Episode) -> Option<Scope> {
    if !visible(value) {
        return None;
    }
    let main = value.split('~').next()?.trim();
    let scope = heading(title, main, slot)?;
    // Extra metadata must not contradict the title's season or episode.
    let check = slot.map_or(Scope::Film, |(s, e)| Scope::Episode(s, e));
    check.permits(value, "").then_some(scope)
}

fn select(title: &str, slot: Episode, cards: &[Row]) -> Result<Option<String>, Failure> {
    let mut article = None;
    for card in cards {
        let [Some(href), alt, caption] = card.as_slice() else {
            continue;
        };
        let Some(label) = alt
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(caption.as_deref())
        else {
            continue;
        };
        if title_scope(title, label, slot).is_none()
            || caption.as_deref().is_some_and(|s| !visible(s))
            || !visible(href)
        {
            continue;
        }
        let Ok(url) = page_url(SITE, href) else {
            continue;
        };
        let slug = url[SITE.origin.len()..].trim_matches('/');
        if !slug.contains('-') || slug.contains('.') {
            continue;
        }
        if article.as_ref().is_some_and(|old| old != &url) {
            return Err(Failure::Unavailable);
        }
        article = Some(url);
    }
    Ok(article)
}

fn lookup(title: &str, slot: Episode) -> Result<String, Failure> {
    // Reserve the fourth distinct GET for the matched article.
    for n in 1..=3 {
        let path = if n == 1 {
            "/".to_owned()
        } else {
            format!("/page/{n}/")
        };
        let body = get(&format!("{}{path}", SITE.origin))?;
        let cards = rows(
            &body,
            "ul.recent-movies li.thumb",
            &[
                ("figure a[href]", "href"),
                ("img.nx-poster", "alt"),
                ("figcaption p", ""),
            ],
        )?;
        if let Some(article) = select(title, slot, &cards)? {
            return Ok(article);
        }
        if cards.len() < 10 {
            break;
        }
    }
    Err(Failure::Unavailable)
}

fn controls(scope: Scope, items: &[Row]) -> Vec<Row> {
    let mut out = Vec::new();
    let mut active = scope == Scope::Film;
    let mut hint = String::new();
    for item in items {
        let [href, label, lang, mime, child] = item.as_slice() else {
            continue;
        };
        let label = label.as_deref().unwrap_or_default();
        let Some(href) = href else {
            // A paragraph can enclose the server or the episode heading.
            // A bare link paragraph never starts an episode by itself.
            if let Scope::Season(s, e) | Scope::Episode(s, e) = scope {
                let exact = Scope::Season(s, e).permits(label, "");
                if child.is_some()
                    && !exact
                    && visible(label)
                    && Scope::Episode(s, e).permits(label, "")
                {
                    continue;
                }
                active = exact && visible(label);
            } else {
                active = visible(label) && Scope::Film.permits(label, "");
            }
            hint.clear();
            if active {
                hint = steps::delivery(label, steps::quality(label).unwrap_or_default());
            }
            continue;
        };
        if !active || !visible(href) || !visible(label) {
            continue;
        }
        let lower = label.to_ascii_lowercase();
        let caption = href.ends_with(".vtt") || href.ends_with(".srt");
        let stream = href.ends_with(".m3u8") && lower.contains("watch");
        // External controls may only become installed-player proposals.
        // The shared resolver restricts actual media to this publisher.
        if !caption && !stream && (href.starts_with('/') || href.starts_with(SITE.origin)) {
            continue;
        }
        let label = if caption {
            label.to_owned()
        } else {
            steps::with_delivery(label, &hint)
        };
        out.push(vec![
            Some(href.clone()),
            Some(label),
            lang.clone(),
            mime.clone(),
        ]);
    }
    out
}

// The host accepts 512 bytes per selector. Keep boundaries in the same
// DOM scan as the anchors so a rejected button cannot move to another cut.
fn control_selector(scope: Scope) -> String {
    let (boundaries, external) = if scope == Scope::Film {
        ("", "div.mod a[data-wpel-link=external]")
    } else {
        ("h3,h4,h5,p,hr,", "a[data-wpel-link=external]")
    };
    let local = ":is(section.left-wrapper,.entry-content) a:is([href$='.m3u8'],[href$='.vtt'],[href$='.srt'])";
    format!("{boundaries}:is({external},{local}){}", steps::CLEAR)
}

pub(super) fn resolve(
    kind: &str,
    target: &ImdbTarget<'_>,
    title: &str,
    links: &mut Links,
) -> Result<Choices, Failure> {
    if !matches!(kind, "movie" | "series") || !target.supports(kind) {
        return Err(Failure::Unsupported);
    }
    let article = lookup(title, target.episode)?;
    let body = get(&article)?;
    imdb(
        target.imdb,
        &rows(&body, r#"a[href*="imdb.com/title/"]"#, &[("", "href")])?,
    )?;
    let titles = rows(&body, "h1.page-title, h2.kno-ecr-pt", &[("", "")])?;
    let scope = title_scope(title, text(&titles)?, target.episode).ok_or(Failure::Stale)?;
    let selector = control_selector(scope);
    let items = rows(
        &body,
        &selector,
        &[
            ("", "href"),
            ("", ""),
            ("", "hreflang"),
            ("", "type"),
            ("a[href]", "href"),
        ],
    )?;
    let files = controls(scope, &items);
    let exact = target
        .episode
        .map_or(Scope::Film, |(s, e)| Scope::Episode(s, e));
    direct::routed(SITE, kind, exact, &files, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;

    const TITLE: &str = "River Road (2023)";

    fn card(href: &str, label: &str) -> Row {
        vec![Some(href.into()), Some(label.into()), None]
    }

    fn control(href: Option<&str>, label: &str) -> Row {
        vec![
            href.map(str::to_owned),
            Some(label.into()),
            None,
            None,
            None,
        ]
    }

    #[test]
    fn all_control_scopes_fit_the_host_selector_budget() {
        for scope in [Scope::Film, Scope::Season(2, 3), Scope::Episode(2, 3)] {
            let selector = control_selector(scope);
            assert!(selector.len() <= 512);
            assert_eq!(selector.matches(steps::CLEAR).count(), 1);
        }
    }

    #[test]
    fn exact_recent_title_and_season_are_required_before_article_lookup() {
        let target = Some((2, 3));
        let name = "River Road (2023) Season 2";
        let right = card("/river-road-season-2/", name);
        let cards = [
            card("/old-film/", "River Road (2022) Season 2"),
            card("/other-season/", "River Road (2023) Season 20"),
            card("https://other.example/river-road/", name),
            right.clone(),
        ];
        let article = select(TITLE, target, &cards).unwrap();
        assert_eq!(
            article,
            Some(format!("{}/river-road-season-2/", SITE.origin))
        );
        assert_eq!(
            select(TITLE, target, &[right, card("/copy-one/", name)]),
            Err(Failure::Unavailable)
        );
        assert_eq!(title_scope(TITLE, name, None), None);
        assert!(!SITE.supports("anime"));
    }

    #[test]
    fn public_episode_siblings_end_at_a_new_heading_or_break() {
        let rows = [
            control(None, "Episode 03 720p"),
            control(Some("/media/S02E03.m3u8"), "Watch"),
            control(Some("/media/S02E03.vtt"), "English subtitles"),
            control(Some("https://vcloud.fit/file/River003"), "V-Cloud"),
            control(Some("https://hubcdn.example/file/Other"), "External"),
            control(None, "Episode 30"),
            control(Some("https://vcloud.fit/file/River030"), "Other"),
            control(None, "Episode 03-07"),
            control(Some("https://vcloud.fit/file/Combined"), "Combined"),
            control(None, "Episode 03"),
            control(None, ""),
            control(Some("https://vcloud.fit/file/AfterBreak"), "Other"),
        ];
        let files = controls(Scope::Season(2, 3), &rows);
        let mut links = Links::default();
        let selected =
            direct::routed(SITE, "series", Scope::Episode(2, 3), &files, &mut links).unwrap();
        assert!(selected.direct);
        assert_eq!(selected.tracks.len(), 1);
        assert_eq!(
            selected.tracks[0].deferred_key.as_deref(),
            Some("extract/host/vcloud.fit/csx1.file.River003")
        );
        let group = links.segment(Edition::series(), "selection").unwrap();
        assert!(group.tracks.iter().any(|t| t.kind == "subtitle"));
        assert!(group.tracks.iter().any(|t| t.kind == "video"));
    }
}
