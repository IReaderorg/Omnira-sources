// SPDX-License-Identifier: Apache-2.0
//! Redowan-CloudStream@c9d14515cf4cba26c1843a8b0e5cd22f3da289b6
//! Mlsbd/src/main/kotlin/com/redowan/MlsbdProvider.kt. Public HTML fallback and download section behavior independently implemented. No upstream source included.
//! Also BDIX-ftp-server-CloudStream@c250079a779337f32af31525cf8a00eca5d880ac, MlsbdProvider.kt.
//! CNCVerse-Cloud-Stream-Extension d52d5a96df01003d511d1d4f82ba66031d0e469f:
//! MLSBDProvider/src/main/kotlin/com/cncverse/MlsbdPlugin.kt registers
//! MlsbdProvider, GDFlix and HubCloud. Only exact installed public routes.
//! No bundled host adapters, session data or generated links.
#[path = "../../../hi/skymovieshd/src/article.rs"]
mod article;
#[path = "../../../hi/skymovieshd/src/registered.rs"]
pub mod registered;
use omnira_regional_video::{
    Guest, media, routing,
    web::{self, Episode, Hosted, Result, Row, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
    templates::playback::Links,
};
use std::collections::BTreeSet;

const SECTIONS: bool = true;
const DENIED: &str = concat!(
    "[data-paid],[data-premium],[data-locked],[data-protected],[data-login],[data-authorization],",
    "[disabled],[aria-disabled=true],[onclick],[hidden],[data-drm],[data-license],[data-key],",
    "[data-referer],[data-cookie],[data-headers],[data-encrypted],[data-requires-login],.locked,.premium"
);

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.bn.mlsbd";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "mlsbd";
    const NAME: &'static str = "MLSBD";
    const LANG: &'static str = "bn";
    const BASE: &'static str = "https://mlsbd.co";
    const INFO: &'static str =
        "সিনেমা ও সিরিজ খুঁজুন। সরাসরি ভিডিও এবং স্পষ্ট পর্ব নম্বর থাকলে সেগুলো বেছে নিন।";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest Movies"),
        ("bangla-dubbed", "Bangla Dubbed"),
        ("dual-audio-movies", "Multi Audio Movies"),
        ("tv-series", "TV Series"),
        ("foreign-language-film", "Foreign Language Film"),
        ("bollywood-movies", "Bollywood Movies"),
        ("bangla-movies", "Bengali Movies"),
        ("hollywood-movies", "Hollywood Movies"),
        ("natok-teleflim", "Natok & Telefilm"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let mut url = format!("{}/", Self::BASE);
        if section != "latest" {
            url.push_str(&format!("category/{section}/"));
        }
        if n > 1 {
            url.push_str(&format!("page/{n}/"));
        }
        cards(&url, Some(n + 1))
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 || article::exclude(query) {
            return Ok(web::empty());
        }
        cards(&web::query(&format!("{}/", Self::BASE), "s", query)?, None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::route(path)?.trim_end_matches('/');
        if slug.is_empty()
            || slug.contains('/')
            || !slug.contains('-')
            || slug.ends_with(".json")
            || slug.ends_with(".html")
            || slug.starts_with("wp-")
        {
            return Err(Failure::InvalidResponse);
        }
        article::kind(path)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        for row in web::rows(
            body,
            ".post-meta, .category, h1, .single-post-title, .name, .category-unrated, .category-1816",
            &[("", ""), ("", "class")],
            64,
        )? {
            if web::field(&row, 0).is_some_and(article::exclude)
                || web::field(&row, 1)
                    .is_some_and(|v| article::exclude(v) || v.contains("category-1816"))
            {
                return Err(Failure::Permission);
            }
        }
        web::info::<Self>(
            path,
            body,
            &[
                (".single-post-title", ""),
                (".storyline, .details", ""),
                ("img.aligncenter", "data-src"),
                (".name", ""),
                ("img.aligncenter", "src"),
            ],
            Some(".post-meta .category"),
        )
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        article::episodes_with(path, body, candidate)
    }

    fn playable(target: &str) -> bool {
        article::playable(target)
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        article::load(target, links)
    }

    fn selection(request: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let tracks = article::tracks(target, Some(edition.work_kind), candidate)?;
        let mut seen = BTreeSet::new();
        let mut direct = Vec::new();
        let mut pending = Vec::new();
        for track in tracks {
            if !seen.insert(track.key.clone()) {
                continue;
            }
            if track.deferred_key.is_some() {
                if pending.len() < 16 {
                    pending.push(track);
                }
            } else if direct.len() < 64 && (track.kind == "video" || direct.len() < 63) {
                direct.push(track);
            }
        }
        direct.extend(pending);
        routing::selected(request, edition, Self::NAME, direct)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

fn cards(url: &str, more: Option<u32>) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        &body,
        "div.single-post:not(.category-unrated):not(.category-1816)",
        &[
            (".thumb > a", "href"),
            (".post-title", ""),
            (".thumb img", "src"),
            ("", ""),
            ("a[href*='/category/unrated/']", "href"),
            (".thumb img", "data-src"),
            (".thumb img", "data-lazy-src"),
        ],
        256,
    )? {
        let (Some(url), Some(title)) = (web::field(&row, 0), web::field(&row, 1)) else {
            continue;
        };
        if article::exclude(title)
            || web::field(&row, 3).is_some_and(article::exclude)
            || web::field(&row, 4).is_some()
        {
            continue;
        }
        if let Some(mut book) = web::item::<Registration>(url, title, None)
            && seen.insert(book.key.clone())
        {
            book.cover_url = [5, 6, 2].into_iter().find_map(|i| {
                web::item::<Registration>(url, title, web::field(&row, i))?.cover_url
            });
            page.books.push(book);
        }
    }
    if let Some(next) = more {
        let selector = format!("a.next.page-numbers, a[rel=next], a[href$='/page/{next}/']");
        page.has_next_page =
            !page.books.is_empty() && !web::rows(&body, &selector, &[("", "href")], 16)?.is_empty();
    }
    Ok(page)
}

fn candidate(url: &str, label: &str, lang: Option<&str>, mime: Option<&str>) -> Option<Track> {
    if !omnira_regional_video::players::public_hint(label)
        || label.split(|c: char| !c.is_alphanumeric()).any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "paid" | "members" | "protected" | "encrypted"
            )
        })
    {
        return None;
    }
    let (site, _) = url.strip_prefix("https://")?.split_once('/')?;
    let origin = &url[..8 + site.len()];
    // Existing Redowan hosts keep their original keys. For the CNCVerse
    // HubCloud registration reuse the installed file-page adapter exactly.
    let mut service = match site {
        "hubcloud.foo" => registered::routes::km_file(url)?,
        "new3.multicloudlinks.com" => {
            if !registered::control(url) {
                return None;
            }
            let id = url.strip_prefix("https://new3.multicloudlinks.com/view/")?;
            let asset = format!("cloud1.view.{id}");
            routing::by_origin(&format!("{site}-{asset}"), "MultiCloud", origin, &asset).ok()?
        }
        "new2.gdflix.cfd" | "new3.gdflix.cfd" | "new4.gdflix.cfd" | "gdflix.vip"
        | "new10.gdflix.io" => {
            if !registered::control(url) {
                return None;
            }
            let asset = routing::file_link(origin, url)?;
            routing::by_origin(&format!("{site}-{asset}"), "GDFlix", origin, &asset).ok()?
        }
        _ if site.starts_with("hubcloud.") || site.split('.').any(|word| word == "gdflix") => {
            return None;
        }
        _ => return article::track(url, label, lang, mime),
    };
    if !routing::ROUTING.supported() || mime.is_some_and(|v| !v.eq_ignore_ascii_case("text/html")) {
        return None;
    }
    media::describe_choice(&mut service, label, "Multi Audio");
    Some(service)
}

// Normalize only a complete Epi marker. The shared article parser still
// enforces range, pack, title, season and filename consistency.
fn episode_label(label: &str) -> String {
    let mut result = String::new();
    let mut start = 0;
    for (i, _) in label.to_ascii_lowercase().match_indices("epi") {
        if label[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
        {
            continue;
        }
        let suffix = label[i + 3..].trim_start_matches(['-', ' ']);
        if !suffix.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        result.push_str(&label[start..i]);
        result.push_str("Episode ");
        start = label.len() - suffix.len();
    }
    result.push_str(&label[start..]);
    result
}

fn article_rows(path: &str, html: &str) -> Result<(String, Vec<Row>)> {
    let title = Registration::details(path, html)?.title;
    // Protected or unrelated headings always close the preceding section.
    // Treat contradictory copies as unavailable, regardless of row order.
    let deny = format!(":is({DENIED})");
    let ignored = web::rows(
        html,
        &format!(".post-content :is(a,.post-section-title){deny}"),
        &[("", "href"), ("", "")],
        256,
    )?;
    let mut ignored = ignored.into_iter().collect::<BTreeSet<_>>();
    ignored.extend(web::rows(
        html,
        &format!("{deny} :is(.post-section-title, .post-content a, .post-content p a)"),
        &[("", "href"), ("", "")],
        256,
    )?);
    let mut rows = web::rows(
        html,
        ".post-content .post-section-title:not([href]), .post-content a.Dbtn[href]:not(.watch), .post-content p a[href]:is(.hd,.sd,.hevc):not(.watch)",
        &[
            ("", "href"),
            ("", ""),
            ("", "hreflang"),
            ("", "type"),
            ("", "class"),
        ],
        256,
    )?;
    rows.retain_mut(|row| {
        let blocked = ignored.contains(&row[..2]);
        let boundary = row[0].is_none();
        if boundary && blocked {
            row[4] = None;
            return true;
        }
        if blocked {
            return false;
        }
        if let Some(label) = &mut row[1] {
            *label = episode_label(label);
        }
        boundary
            || web::field(row, 4).is_some_and(|v| {
                v.split_whitespace()
                    .any(|token| matches!(token, "hd" | "sd" | "hevc"))
            })
    });
    Ok((title, rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_episode_labels_are_normalized() {
        assert_eq!(episode_label("Download Epi-09"), "Download Episode 09");
        assert_eq!(episode_label("Epi 3-9"), "Episode 3-9");
        assert_eq!(episode_label("Epic Episode 3"), "Epic Episode 3");
        assert_eq!(episode_label("EPI03"), "Episode 03");
    }
}
