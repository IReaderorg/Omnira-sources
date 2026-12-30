// SPDX-License-Identifier: GPL-3.0-or-later
//! Animeler and AsyaDizi can place title and artwork next to the link.
//! Keep route validation, Turkish filtering and playback in BigBull Public.
use bigbull_public::{Provider, api, page_of};
use omnira_source_sdk::{
    capabilities::Failure,
    host::{http, utilities},
    protocol::{BookPage, HostHttpRequest},
};

fn fetch<T: Provider>(url: &str) -> Result<String, Failure> {
    if !url
        .strip_prefix(T::BASE)
        .is_some_and(|p| p.starts_with('/') && !p.starts_with("//"))
        || url.contains(['#', '\\'])
        || url.len() > 4096
    {
        return Err(Failure::Permission);
    }
    let mut request = HostHttpRequest::get(url);
    request.allow_redirects = false;
    request.use_cookies = false;
    let response = http::request(&request).map_err(|code| match code.as_str() {
        "source.permission" => Failure::Permission,
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.subscription" => Failure::Subscription,
        "source.region" => Failure::Region,
        "source.rate_limited" => Failure::RateLimited,
        "source.unavailable" => Failure::Unavailable,
        "source.removed" => Failure::Removed,
        "source.stale" => Failure::Stale,
        "source.invalid_response" => Failure::InvalidResponse,
        _ => Failure::Network,
    })?;
    if response.final_url != url {
        return Err(Failure::Permission);
    }
    if response
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || response.body.contains("<title>Just a moment...</title>")
        || response
            .body
            .contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    match response.status {
        200 if response.body.is_empty() || response.body.len() > 2 * 1024 * 1024 => {
            Err(Failure::InvalidResponse)
        }
        200 => Ok(response.body),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        403 | 300..=399 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

pub struct Layout {
    pub containers: &'static str,
    pub title: &'static str,
    pub grid: Option<&'static str>,
}

// Only inert attribute values go into the local DOM parser. Re-projecting
// sibling cards through page_of keeps the same path, media and title checks
// as ordinary anchors without making a second site request.
fn attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn catalog<T: Provider>(
    html: &str,
    layout: Layout,
    filter: Option<&str>,
) -> Result<BookPage, Failure> {
    let grid = layout.grid.unwrap_or("a[href]");
    let mut page = page_of::<T>(html, grid, filter)?;
    let rows = utilities::html_rows(
        html,
        layout.containers,
        &[
            ("a[href]", "href"),
            ("a[href]", "title"),
            ("img", "title"),
            (layout.title, ""),
            ("img", "alt"),
            ("a[href]", ""),
            ("img", "data-src"),
            ("img", "data-original"),
            ("img", "data-lazy-src"),
            ("img", "src"),
        ],
        512,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let mut cards = String::new();
    for row in rows {
        let field = |i: usize| {
            row.get(i)?
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };
        let Some(href) = field(0).and_then(|s| s.split('?').next()) else {
            continue;
        };
        let Some(path) = href.strip_prefix(T::BASE).unwrap_or(href).strip_prefix('/') else {
            continue;
        };
        if path.len() > 156
            || !path
                .trim_end_matches('/')
                .split('/')
                .all(|s| api::slug(s).is_some())
        {
            continue;
        }
        let Some(title) = (1..=5)
            .filter_map(field)
            .find(|s| !s.eq_ignore_ascii_case("poster"))
            .and_then(api::name)
        else {
            continue;
        };
        let Some(image) = (6..=9).find_map(field).filter(|s| s.len() <= 2048) else {
            continue;
        };
        if cards.len() > 1024 * 1024 {
            return Err(Failure::InvalidResponse);
        }
        // page_of also checks the anchor's visible access and content
        // warnings. Preserve these when title and artwork are siblings.
        let text = field(5).unwrap_or_default();
        if text.len() > 2048 {
            continue;
        }
        cards.push_str(&format!(
            r#"<a href="/{path}" title="{}"><img src="{}">{}</a>"#,
            attribute(title),
            attribute(image),
            attribute(text)
        ));
    }
    if !cards.is_empty() {
        let mut seen: std::collections::BTreeSet<_> =
            page.books.iter().map(|b| b.key.clone()).collect();
        for book in page_of::<T>(&cards, "a[href]", filter)?.books {
            if seen.insert(book.key.clone()) {
                page.books.push(book);
                if page.books.len() > 512 {
                    return Err(Failure::InvalidResponse);
                }
            }
        }
    }
    // Only the absence of grid anchors permits the legacy layout.
    // Filtering out every card must not make navigation into results.
    if page.books.is_empty()
        && layout.grid.is_some()
        && utilities::html_rows(html, grid, &[("", "href")], 512)
            .map_err(|_| Failure::InvalidResponse)?
            .is_empty()
    {
        return page_of::<T>(html, "a[href]", filter);
    }
    Ok(page)
}

pub fn list<T: Provider>(section: &str, n: u32, layout: Layout) -> Result<BookPage, Failure> {
    if n != 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let i = T::LISTS
        .iter()
        .position(|(id, _)| *id == section)
        .ok_or(Failure::Unsupported)?;
    let path = T::PATHS.get(i).ok_or(Failure::Unsupported)?;
    catalog::<T>(&fetch::<T>(&format!("{}/{path}", T::BASE))?, layout, None)
}

pub fn search<T: Provider>(q: &str, n: u32, layout: Layout) -> Result<BookPage, Failure> {
    if n != 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let (path, key) = T::SEARCH;
    let url = utilities::query(&format!("{}/{path}", T::BASE), key, q)
        .map_err(|_| Failure::InvalidResponse)?;
    // The anime search endpoint also matches translated titles. AsyaDizi
    // searches an unfiltered feed and still needs local title matching.
    let filter = layout.grid.is_none().then_some(q);
    catalog::<T>(&fetch::<T>(&url)?, layout, filter)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn card_data_cannot_create_another_anchor() {
        assert_eq!(
            attribute("Çağrı & \"<a>\""),
            "Çağrı &amp; &quot;&lt;a&gt;&quot;"
        );
    }
}
