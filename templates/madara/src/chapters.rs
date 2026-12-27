// Adapted from IReader-extensions. This Source Code Form is subject to
// the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was
// not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use nextreader_source_sdk::host::{html::Node, utilities};
use nextreader_template_simple_html::factory::novel::{has_next, named_chapter};
use std::collections::BTreeSet;

const LOCKED: &str = ".fa-lock, a.locked, a.premium, a.chapter-locked, a.chapter-protected";

fn form(url: String, data: &str) -> HostHttpRequest {
    let mut request = HostHttpRequest::post(url, data);
    request.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    request.allow_redirects = false;
    request.use_cookies = false;
    request
}

pub(super) fn book_form(key: &str) -> HostHttpRequest {
    form(format!("{}/ajax/chapters/", key.trim_end_matches('/')), "")
}

fn challenge(response: &HostHttpResponse) -> Result<(), String> {
    if response.headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("cf-mitigated") && value.eq_ignore_ascii_case("challenge")
    }) {
        return Err(Failure::Verification.into());
    }
    match response.status {
        401 => Err(Failure::Authentication.into()),
        402 => Err(Failure::Subscription.into()),
        403 => Err(Failure::Permission.into()),
        429 => Err(Failure::RateLimited.into()),
        500..=599 => Err(Failure::Unavailable.into()),
        _ => Ok(()),
    }
}

/// A verification or subscription page is never an empty archive and must
/// not trigger a request to another form.
pub fn index_document(response: &HostHttpResponse) -> Result<Node, String> {
    challenge(response)?;
    let doc = Node::parse(&response.body)?;
    if doc
        .select_first("#challenge-form, #cf-challenge-running")?
        .is_some()
    {
        return Err(Failure::Verification.into());
    }
    if doc.select_first(".post-password-form")?.is_some()
        || (doc
            .select_first(".chapter-protected, .chapter-locked")?
            .is_some()
            && doc.select_first("li.wp-manga-chapter")?.is_none())
    {
        return Err(Failure::Subscription.into());
    }
    Ok(doc)
}

pub(super) fn fetch<P: Profile>(
    site: &Madara<P>,
    key: &str,
    page: Option<u32>,
) -> Result<ChapterPage, String> {
    let def = site.definition();
    let action = Operation::Chapters(key, page);
    if P::INDEX == Index::PerBook && P::BOOK_POST_FALLBACK {
        def.validate()?;
        let first = site.request(&def, action)?;
        return posted(site, &def, key, page, [first, form(key.into(), "")])?
            .ok_or_else(|| Failure::Unavailable.into());
    }
    let response = def.response(site, action)?;
    if P::INDEX == Index::WordPress {
        let doc = index_document(&response)?;
        let id = doc
            .select_first(".rating-post-id")?
            .and_then(|el| el.attr("value"))
            .filter(|s| !s.is_empty() && s.len() <= 20 && s.bytes().all(|c| c.is_ascii_digit()));
        let forms = if let Some(id) = id {
            let body = format!("action=manga_get_chapters&manga={id}");
            Some([
                form(def.link(key, "/wp-admin/admin-ajax.php", Use::Page)?, &body),
                form(def.link(key, "/ajax/chapters/", Use::Page)?, &body),
            ])
        } else if P::BOOK_POST_FALLBACK
            && doc
                .select_first(".rating-post-id, li.wp-manga-chapter")?
                .is_none()
            && doc
                .select_first(".post-title h1, #manga-chapters-holder")?
                .is_some()
        {
            Some([book_form(key), form(key.into(), "")])
        } else {
            None
        };
        drop(doc);
        if let Some(forms) = forms
            && let Some(result) = posted(site, &def, key, page, forms)?
        {
            return Ok(result);
        }
    }
    site.parse_chapters(&def, key, page, &response)
}

// Only an empty public index can advance to the second form. A loading
// indicator, permission failure or challenge is never evidence of no rows.
fn posted<P: Profile>(
    site: &Madara<P>,
    def: &Definition<'_>,
    key: &str,
    page: Option<u32>,
    forms: [HostHttpRequest; 2],
) -> Result<Option<ChapterPage>, String> {
    let action = Operation::Chapters(key, page);
    for mut req in forms {
        let url = def.link(key, &req.url, Use::Page)?;
        site.headers(action, &mut req.headers)?;
        site.authorize(action, &mut req)?;
        if req.url != url {
            return Err(Failure::Permission.into());
        }
        let index = site.send(&req)?;
        if index.final_url != url {
            return Err(invalid());
        }
        let missing = P::INDEX == Index::WordPress && matches!(index.status, 404 | 405);
        if matches!(index.body.trim(), "" | "0" | "-1") {
            challenge(&index)?;
            if index.status == 200 || missing {
                continue;
            }
            return Err(invalid());
        }
        let doc = index_document(&index)?;
        if missing {
            continue;
        }
        def.check_response(&url, &index)?;
        if doc.select_first("li.wp-manga-chapter")?.is_some() {
            drop(doc);
            return site.parse_chapters(def, key, page, &index).map(Some);
        }
        complete_index(&doc)?;
    }
    Ok(None)
}

fn complete_index(doc: &Node) -> Result<(), String> {
    if doc
        .select_first(concat!(
            ".chapter-listing .load-more, .chapter-listing .load-ajax, ",
            ".listing-chapters_wrap .load-more, .listing-chapters_wrap .load-ajax, ",
            "#manga-chapters-holder:empty, #manga-chapters-holder[aria-busy=true], ",
            ".chapter-listing[aria-busy=true], .chapter-listing [aria-busy=true], ",
            ".listing-chapters_wrap[aria-busy=true], .listing-chapters_wrap [aria-busy=true], ",
            "li.wp-manga-chapter[aria-busy=true], [aria-busy=true] li.wp-manga-chapter, ",
            ".lcp_prevlink[href], .lcp_nextlink[href]"
        ))?
        .is_some()
    {
        return Err("page.incomplete".into());
    }
    Ok(())
}

pub fn chapter_rows<P: Profile>(
    def: &Definition<'_>,
    key: &str,
    page: u32,
    response: &HostHttpResponse,
) -> Result<ChapterPage, String> {
    if !book::<P>(key) || !(1..=100).contains(&page) {
        return Err(invalid());
    }
    let html = &response.body;
    let lcp = P::INDEX == Index::ListCategoryPosts;
    let (selector, link) = if lcp {
        ("ul[id^=lcp_instance_] > li > a[href]", "")
    } else {
        // Even a successful per-book POST may only contain a preview. LCP
        // owns its own explicit continuation, all other indexes must be whole.
        complete_index(&index_document(response)?)?;
        (
            "li.wp-manga-chapter:not(.locked):not(.premium):not(.chapter-locked):not(.chapter-protected)",
            "a[href]",
        )
    };
    let mut chapters = Vec::new();
    let mut dates = Vec::new();
    let mut seen = BTreeSet::new();
    let prefix = format!("{}/", key.trim_end_matches('/'));
    let alternate = prefix.replacen(&format!("/{}/", P::BOOK), &format!("/{}/", P::CHAPTER), 1);
    let mut add = |href: String, name: String, date: String| -> Result<(), String> {
        let title = name.trim().to_owned();
        let href = href.trim();
        // translatinChapters omits placeholder rows and recommendations.
        // Keep the URL check after resolution too, including for dot segments.
        if P::INDEX == Index::Archive {
            let local_path = href.starts_with('/') && !href.starts_with("//");
            if title.is_empty() || !(local_path || href.starts_with(&prefix)) {
                return Ok(());
            }
        }
        if title.is_empty() || href.is_empty() {
            return Err(invalid());
        }
        let url = page_link(def, key, href)?;
        // TranslatinOtaku also lists recommendations in the same AJAX response.
        // Keep the selected book's distinct part URLs in their supplied order.
        if P::INDEX == Index::Archive && (url == prefix || !url.starts_with(&prefix)) {
            return Ok(());
        }
        if !chapter::<P>(&url)
            || (!lcp && !url.starts_with(&prefix) && !url.starts_with(&alternate))
        {
            return Err(invalid());
        }
        if seen.insert(url.clone()) {
            let mut item = named_chapter(url, title);
            if lcp || item.number.is_none() || item.title.contains(',') {
                item.number = chapter_number(&item.title, lcp);
            }
            chapters.push(item);
            dates.push(date);
        }
        Ok(())
    };
    if HTML_ROWS.supported() {
        let fields = [
            (link, "href"),
            (link, ""),
            ("time", "datetime"),
            (".chapter-release-date, i", ""),
            (LOCKED, ""),
        ];
        for mut row in utilities::html_rows(html, selector, &fields, 10_000)? {
            if row.len() != fields.len() {
                return Err(invalid());
            }
            if row[4].is_some() {
                continue;
            }
            let date = row[2].take().or_else(|| row[3].take()).unwrap_or_default();
            add(
                row[0].take().unwrap_or_default(),
                row[1].take().unwrap_or_default(),
                date,
            )?;
        }
    } else {
        for row in Node::parse(html)?.select(selector)? {
            let mut date = None;
            let anchor = if lcp {
                row
            } else {
                if row.select_first(LOCKED)?.is_some() {
                    continue;
                }
                date = row
                    .select_first("time")?
                    .and_then(|time| time.attr("datetime"));
                if date.is_none() {
                    date = row
                        .select_first(".chapter-release-date, i")?
                        .map(|node| node.text());
                }
                match row.select_first(link)? {
                    Some(anchor) => anchor,
                    None if P::INDEX == Index::Archive => continue,
                    None => return Err(invalid()),
                }
            };
            add(
                anchor.attr("href").ok_or_else(invalid)?,
                anchor.text(),
                date.unwrap_or_default(),
            )?;
        }
    }
    if chapters.is_empty() {
        return Err(Failure::Unavailable.into());
    }
    if DATES.supported() && dates.iter().any(|d| !d.is_empty()) {
        let texts = dates
            .iter()
            .map(|d| if d.len() <= 128 { d.as_str() } else { "" })
            .collect::<Vec<_>>();
        let reference = response
            .headers
            .iter()
            .find_map(|(name, value)| name.eq_ignore_ascii_case("date").then_some(value.as_str()));
        for (row, date) in chapters
            .iter_mut()
            .zip(utilities::dates(&texts, reference)?)
        {
            row.date_upload = date;
        }
    }
    let mut has_next_page = false;
    if lcp {
        let doc = Node::parse(html)?;
        if doc.select_first("a.lcp_nextlink[href]")?.is_some() {
            if !has_next(def, &doc, key, "a.lcp_nextlink[href]", "lcp_page0", page)? {
                return Err("page.incomplete".into());
            }
            has_next_page = true;
        }
    } else if P::INDEX != Index::Archive {
        chapters.reverse();
    }
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

fn chapter_number(title: &str, lcp: bool) -> Option<f32> {
    let lower;
    let token = if lcp {
        // TuNovelaLigera titles can contain a series or volume number first.
        lower = title.to_lowercase();
        let (_, tail) = lower
            .split_once("capítulo")
            .or_else(|| lower.split_once("capitulo"))?;
        tail.strip_prefix(char::is_whitespace)?
            .trim_start()
            .split(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | ','))
            .next()?
    } else {
        title
            .split(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | ','))
            .find(|s| s.as_bytes().first().is_some_and(u8::is_ascii_digit))?
    };
    token
        .trim_end_matches(['.', ','])
        .replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite())
}
