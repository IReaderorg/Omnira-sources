// Adapted from IReader-extensions, sources/multisrc/readwn/ReaderWnScraper.kt.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_source_sdk::capabilities::{CHAPTER_HTML, Capability};
use omnira_source_sdk::host::{html::Node, utilities};
use omnira_source_sdk::page::Action;
use omnira_source_sdk::protocol::{
    BookDetails, BookItem, BookPage, ChapterItem, ChapterPage, ChapterPageContent, FilterValue,
    HostHttpRequest, HostHttpResponse, Listing, SourceManifest,
};
use omnira_source_sdk::simple::{encode_query_component, extract_details};
use omnira_template_simple_html::factory::{
    Browse, Definition, Factory, Operation, Site, Use, novel, page_window,
};
use std::collections::BTreeSet;

const INVALID: &str = "source.invalid_response";
const LIMIT: &str = "source.limit";
const LAST_LIST_PAGE: u32 = 998;
const CHAPTER_LIMIT: usize = 10_000;

/// The host installs each flavor independently. No variant shares another's
/// approved origins, cookies, settings or book keys.
pub trait Flavor: Default {
    const VERSION: u32 = 1;
    const ID: &'static str;
    const NAME: &'static str;
    const BASE: &'static str;
}

#[derive(Default)]
pub struct Reader<F>(pub F);

pub type ReadWn<F> = Factory<Reader<F>>;

fn novel_path<'a>(base: &str, key: &'a str) -> Option<&'a str> {
    let path = key
        .strip_prefix(base)?
        .strip_prefix("/novel/")?
        .strip_suffix(".html")?;
    (!path.is_empty() && !path.contains(['/', '?', '#'])).then_some(path)
}

fn chapter_key(base: &str, key: &str) -> bool {
    novel_path(base, key)
        .and_then(|path| path.rsplit_once('_'))
        .is_some_and(|(book, n)| {
            !book.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
                && n.parse::<usize>()
                    .is_ok_and(|value| (1..=CHAPTER_LIMIT).contains(&value))
        })
}

// The displayed count drives generated chapter keys. Never use views,
// ratings or a conflicting total to construct those keys.
fn chapter_count(doc: &Node) -> Result<usize, String> {
    let mut labelled = None;
    let mut bare = Vec::new();
    for stat in doc.select(".header-stats span")? {
        let text = stat.text();
        let text = text.trim();
        let lower = text.to_ascii_lowercase();
        if let Some(raw) = chapter_label(&lower) {
            let n = positive_count(raw.trim()).ok_or(INVALID)?;
            if labelled.replace(n).is_some_and(|prev| prev != n) {
                return Err(INVALID.into());
            }
        } else if let Some(n) = positive_count(text)
            && stat.select_first("strong")?.is_some()
        {
            bare.push(n);
        }
    }
    match (labelled, bare.as_slice()) {
        (Some(count), _) => Ok(count),
        (None, [count]) => Ok(*count),
        _ => Err(INVALID.into()),
    }
}

fn chapter_label(lower: &str) -> Option<&str> {
    lower
        .strip_suffix("chapters")
        .or_else(|| lower.strip_suffix("chapter"))
        .or_else(|| lower.strip_prefix("chapters:"))
}

fn positive_count(raw: &str) -> Option<usize> {
    if raw.is_empty() || !raw.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|n| *n > 0)
}

fn public_get(url: impl Into<String>) -> HostHttpRequest {
    let mut request = HostHttpRequest::get(url);
    request.use_cookies = false;
    request.allow_redirects = false;
    request
}

// ReaderWnScraper.getListRequest resolves the Location against the POST,
// never the site root. Only a single anonymous GET may follow that form.
fn search_target(
    def: &Definition<'_>,
    endpoint: &str,
    reply: &HostHttpResponse,
) -> Result<String, String> {
    let mut locations = reply
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("location"));
    let (_, location) = locations.next().ok_or(INVALID)?;
    if reply.final_url != endpoint || locations.next().is_some() || location.trim().is_empty() {
        return Err(INVALID.into());
    }
    def.link(endpoint, location, Use::Page)
        .map_err(|_| "source.permission".into())
}

impl<F: Flavor> Site for Reader<F> {
    fn definition(&self) -> Definition<'_> {
        Definition::custom(SourceManifest {
            id: F::ID.into(),
            name: F::NAME.into(),
            lang: "en".into(),
            version: F::VERSION,
            nsfw: false,
            base_urls: vec![F::BASE.into()],
            supports_latest: false,
            description: format!("Reads English web novels from {}.", F::NAME),
        })
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![CHAPTER_HTML.required()]
    }

    fn page_actions(&self) -> Vec<Action> {
        vec![Action::BookDetails, Action::Chapters]
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing {
            id: "popular".into(),
            label: "Trending".into(),
        }]
    }

    fn request(
        &self,
        _def: &Definition<'_>,
        action: Operation<'_>,
    ) -> Result<HostHttpRequest, String> {
        match action {
            Operation::Catalog(Browse::Listing("popular"), page @ 1..=LAST_LIST_PAGE, []) => Ok(
                public_get(format!("{}/list/all/all-onclick-{page}.html", F::BASE)),
            ),
            Operation::Details(key) | Operation::Chapters(key, _)
                if novel_path(F::BASE, key).is_some() =>
            {
                Ok(public_get(key))
            }
            Operation::Content(key) if chapter_key(F::BASE, key) => Ok(public_get(key)),
            _ => Err(INVALID.into()),
        }
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        let query = query.trim();
        if page != 1 || query.is_empty() || query.len() > 1024 || !filters.is_empty() {
            return Err(INVALID.into());
        }
        let def = self.definition();
        let endpoint = format!("{}/e/search/index.php", F::BASE);
        let keyword = encode_query_component(query).replace("%20", "+");
        let mut request = HostHttpRequest::post(
            &endpoint,
            format!("show=title&tempid=1&tbname=news&keyboard={keyword}"),
        );
        request.use_cookies = false;
        request.allow_redirects = false;
        request.headers.insert(
            "content-type".into(),
            "application/x-www-form-urlencoded".into(),
        );

        let reply = self.send(&request)?;
        let (url, response) = if matches!(reply.status, 302 | 303) {
            let target = search_target(&def, &endpoint, &reply)?;
            let result = self.send(&public_get(&target))?;
            (target, result)
        } else {
            (endpoint, reply)
        };
        if (300..400).contains(&response.status) {
            return Err(INVALID.into());
        }
        def.check_response(&url, &response)?;
        self.parse_catalog(&def, Browse::Search(query), page, filters, &response)
    }

    fn parse_catalog(
        &self,
        def: &Definition<'_>,
        browse: Browse<'_>,
        page: u32,
        _filters: &[FilterValue],
        response: &HostHttpResponse,
    ) -> Result<BookPage, String> {
        let doc = Node::parse(&response.body)?;
        let url = &response.final_url;
        let cover = match browse {
            Browse::Listing(_) => ".novel-cover img",
            Browse::Search(_) => "img",
        };
        let mut seen = BTreeSet::new();
        let mut books = Vec::new();
        for row in doc.select("li.novel-item")? {
            let Some(title) = novel::text(&row, "h4")? else {
                continue;
            };
            // Cards can lead with a genre or badge link.
            let Some(key) = row.select("a[href]")?.into_iter().find_map(|link| {
                let href = link.attr("href")?;
                let key = def.link(url, href.trim(), Use::Page).ok()?;
                novel_path(F::BASE, &key).is_some().then_some(key)
            }) else {
                continue;
            };
            if !seen.insert(key.clone()) {
                continue;
            }
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: novel::cover(def, &row, url, cover)?,
            });
        }
        let has_next_page =
            matches!(browse, Browse::Listing(_)) && page < LAST_LIST_PAGE && !books.is_empty();
        Ok(BookPage {
            books,
            has_next_page,
        })
    }

    fn parse_details(
        &self,
        def: &Definition<'_>,
        key: &str,
        response: &HostHttpResponse,
    ) -> Result<BookDetails, String> {
        novel_path(F::BASE, key).ok_or(INVALID)?;
        let doc = Node::parse(&response.body)?;
        let mut details = extract_details(
            &doc,
            F::BASE,
            key,
            "h1.novel-title",
            Some("span[itemprop=author]"),
            Some(".summary"),
            None,
        )?;
        details.cover_url = novel::cover(def, &doc, key, "figure.cover img")?;
        details.genres = doc
            .select("div.categories > ul > li")?
            .into_iter()
            .map(|node| node.text().trim().to_owned())
            .filter(|text| !text.is_empty())
            .collect();
        details.status = doc
            .select("div.header-stats > spa, div.header-stats > span")?
            .into_iter()
            .find_map(|node| novel::status(&node.text()));
        Ok(details)
    }

    fn parse_chapters(
        &self,
        _def: &Definition<'_>,
        key: &str,
        page: Option<u32>,
        response: &HostHttpResponse,
    ) -> Result<ChapterPage, String> {
        novel_path(F::BASE, key).ok_or(INVALID)?;
        let doc = Node::parse(&response.body)?;
        let count = chapter_count(&doc)?;
        if count > CHAPTER_LIMIT || key.len() > 4096 - 6 {
            return Err(LIMIT.into());
        }

        // Preserve the published one-based chapter path. Avoid expanding a
        // short count field into an unbounded allocation or guest response.
        let stem = key.strip_suffix(".html").ok_or(INVALID)?;
        let per_page = 1024 * 1024 / (key.len() + 128);
        let (window, has_next_page) = page_window(count, page.unwrap_or(1), per_page)?;
        let chapters = window
            .map(|index| {
                let number = index + 1;
                ChapterItem {
                    key: format!("{stem}_{number}.html"),
                    title: format!("Chapter {number}"),
                    number: Some(number as f32),
                    date_upload: None,
                }
            })
            .collect();
        Ok(ChapterPage {
            chapters,
            has_next_page,
        })
    }

    fn parse_content(
        &self,
        _def: &Definition<'_>,
        key: &str,
        response: &HostHttpResponse,
    ) -> Result<Vec<ChapterPageContent>, String> {
        let doc = Node::parse(&response.body)?;
        if doc
            .select_first(concat!(
                ".chapter-locked, .locked-chapter, .chapter-protected, ",
                ".post-password-form, .paywall, .chapter-paywall"
            ))?
            .is_some()
        {
            return Err("source.subscription".into());
        }
        let body = novel::section_html(&doc, &novel::reader_selector(".chapter-content"))?;
        let pages = utilities::chapter(
            &body,
            key,
            "script, style, noscript, button, ins, iframe, .titles, [aria-busy=true]",
            &[F::BASE],
        )?;
        if pages.is_empty()
            || matches!(pages.as_slice(), [ChapterPageContent::Text { text }]
            if text.trim().trim_end_matches(['.', '…']).eq_ignore_ascii_case("loading"))
        {
            return Err(INVALID.into());
        }
        novel::with_title(
            pages,
            novel::text(&doc, &novel::reader_selector(".titles h2"))?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_labels_do_not_consume_other_stats() {
        for (stat, expected) in [
            ("2 chapters", Some(2)),
            ("1 chapter", Some(1)),
            ("chapters: 24", Some(24)),
            ("12 views", None),
            ("4.5 rating", None),
            ("12 views 3 chapters", None),
        ] {
            assert_eq!(
                chapter_label(stat).and_then(|s| positive_count(s.trim())),
                expected
            );
        }
    }

    #[test]
    fn totals_require_one_positive_integer() {
        for invalid in ["", "0", "+3", "-1", "3.5", "2 3", "7k", "1/3"] {
            assert_eq!(positive_count(invalid), None);
        }
        assert_eq!(positive_count("27"), Some(27));
    }
}
