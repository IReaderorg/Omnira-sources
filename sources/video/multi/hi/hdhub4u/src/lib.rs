// SPDX-License-Identifier: Apache-2.0
//! Public, same-origin HDHub4u pages only. Do not send queries to a
//! separate search service. External choices require an installed extractor.
mod mirrors;
#[path = "../../skymovieshd/src/article.rs"]
mod article;
use omnira_regional_video::{
    Guest, routing,
    web::{self, Episode, Hosted, Result, Row, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::{media::Edition, playback::Links},
};
use std::collections::BTreeSet;

const SECTIONS: bool = false;
const CLEAR: &str = concat!(
    ":not([onclick]):not([hidden]):not([data-drm]):not([data-license]):not([data-key])",
    ":not([data-referer]):not([data-cookie]):not([data-headers]):not([data-encrypted])",
    ":not([data-locked],[data-premium],[data-token],[data-protected],.disabled,.locked,.premium)"
);

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.hi.hdhub4u";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "hdhub4u";
    const NAME: &'static str = "HDHub4u";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://new17.hdhub4u.cl";
    const INFO: &'static str = "हाल के पन्नों में शीर्षक खोजें। केवल सीधे उपलब्ध HLS वीडियो और स्पष्ट एपिसोड नंबर।";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "नवीनतम"),
        ("bollywood-movies", "बॉलीवुड"),
        ("hollywood-movies", "हॉलीवुड"),
        ("hindi-dubbed", "हिन्दी डब"),
        ("south-hindi-movies", "दक्षिण भारतीय फ़िल्में"),
        ("web-series", "वेब सीरीज़"),
        ("300mb-movies", "300 MB फ़िल्में"),
        ("hd-movies", "एचडी फ़िल्में"),
        ("punjabi", "पंजाबी"),
        ("gujarati", "गुजराती"),
        ("marathi", "मराठी"),
        ("dual-audio", "दो भाषाएँ"),
        ("netflix", "Netflix"),
        ("amazon-prime-video", "Prime Video"),
        ("wrestling-shows", "कुश्ती"),
        ("animated-movies", "एनीमेशन"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        catalog(section, page, None)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if article::exclude(query) {
            return Ok(web::empty());
        }
        catalog("latest", page, Some(query))
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::route(path)?.strip_suffix('/').unwrap_or(path);
        if slug.contains(['/', '.']) || !slug.contains('-') || article::exclude(slug) {
            return Err(Failure::Permission);
        }
        article::kind(path)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut info = web::info::<Self>(path, body, &[
            ("h1", ""), ("meta[name=description]", "content"),
            ("meta[property='og:image']", "content"), ("title", ""),
        ], Some("a[rel='category tag']"))?;
        if article::exclude(&info.title) || info.genres.iter().any(|g| article::exclude(g)) {
            return Err(Failure::Permission);
        }
        if let Some((title, _)) = info.title.split_once('~') {
            info.title = title.trim().to_owned();
        }
        if info.title.is_empty() {
            return Err(Failure::InvalidResponse);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        if routing::ROUTING.supported() {
            article::episodes_with(path, body, mirrors::candidate)
        } else {
            article::episodes(path, body)
        }
    }

    fn playable(target: &str) -> bool {
        article::playable(target)
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        article::load(target, links)
    }

    fn selection(request: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        mirrors::select(request, edition, target)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);

fn catalog(section: &str, page: u32, query: Option<&str>) -> Result<BookPage> {
    let site = Registration::BASE;
    let root = if section == "latest" {
        format!("{site}/")
    } else if Registration::LISTS.iter().any(|(key, _)| *key == section) {
        format!("{site}/category/{section}/")
    } else {
        return Err(Failure::Unsupported);
    };
    let url = if page == 1 { root } else { format!("{root}page/{page}/") };
    let html = web::fetch::<Registration>(&url)?;
    let rows = web::rows(&html, "ul.recent-movies li.thumb", &[
        ("figure a[href]", "href"), ("img.nx-poster", "alt"),
        ("figcaption p", ""), ("img.nx-poster", "src"), ("img.nx-poster", "data-src"),
    ], 256)?;
    let mut out = web::empty();
    let mut seen = BTreeSet::new();
    let text = query.unwrap_or_default().to_lowercase();
    let mut listed = 0;
    for row in rows {
        let Some(href) = web::field(&row, 0) else { continue };
        let Some(title) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else { continue };
        if article::exclude(title) || web::field(&row, 2).is_some_and(article::exclude) {
            continue;
        }
        let Some(item) = web::item::<Registration>(
            href, title, web::field(&row, 3).or_else(|| web::field(&row, 4)),
        ) else { continue };
        if seen.insert(item.key.clone()) {
            listed += 1;
            let title = title.to_lowercase();
            if text.split_whitespace().all(|term| title.contains(term)) {
                out.books.push(item);
            }
        }
    }
    out.has_next_page = listed >= 10 && !out.books.is_empty();
    Ok(out)
}

// Only literal controls identify media or file references. Stop carrying
// an episode over a section break, a download pack or an unrelated heading.
fn article_rows(path: &str, html: &str) -> Result<(String, Vec<Row>)> {
    let title = Registration::details(path, html)?.title;
    let root = ":is(section.left-wrapper,.entry-content)";
    let selector = format!("{root} :is(h2,h3,h4,h5),{root} a[href]{CLEAR}");
    let rows = web::rows(html, &selector, &[
        ("", "href"), ("", ""), ("", "hreflang"), ("", "type"), ("", "class"),
    ], 512)?;
    let mut episode = String::new();
    let mut quality = None;
    let mut anchors = vec![];
    for mut row in rows {
        let Some(label) = web::field(&row, 1) else { continue };
        let lower = label.to_ascii_lowercase();
        if mirrors::restricted(&lower) {
            if web::field(&row, 0).is_none() {
                episode.clear();
                quality = None;
            }
            continue;
        }
        let Some(href) = web::field(&row, 0) else {
            let height = omnira_regional_video::media::quality(label);
            let episode_label = lower.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
                matches!(w, "ep" | "episode")
                    || (w.starts_with(['e', 's']) && w.bytes().any(|b| b.is_ascii_digit()))
            });
            if article::exclude(label) || lower.contains("pack") || lower.contains("download")
                || lower.contains("episodes")
            {
                episode.clear();
                quality = None;
            } else if episode_label {
                episode = label.to_owned();
                quality = height;
            } else if height.is_some() {
                quality = height;
            } else {
                episode.clear();
                quality = None;
            }
            continue;
        };
        if !mirrors::control(href, &lower) {
            continue;
        }
        let quality_label = quality.map(|n| format!("{n}p")).unwrap_or_default();
        row[1] = Some(format!("{lower} {episode} {quality_label}"));
        anchors.push(row);
    }
    Ok((title, anchors))
}
