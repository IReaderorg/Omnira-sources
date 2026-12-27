// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// Adapted from IReader-extensions, sources/tu/novebo (Novebo.kt).

use nextreader_source_sdk::{
    capabilities::{CHAPTER_HTML, Capability, HTML_ROWS},
    export_extended_source,
    host::{html::Node, utilities},
    page::Action,
    protocol::{
        BookDetails, BookPage, ChapterItem, ChapterPage, ChapterPageContent, FilterValue,
        HostHttpRequest, HostHttpResponse, Listing, SourceManifest,
    },
    simple::encode_query_component,
};
use nextreader_template_serial_fiction::{Grid, document, public_article, texts};
use nextreader_template_simple_html::factory::{
    Browse, Definition, Factory, Operation, Site, Use, novel,
};
use std::collections::BTreeSet;

const BASE: &str = "https://novebo.com";
const INVALID: &str = "source.invalid_response";

#[derive(Default)]
pub struct Novebo;

impl Site for Novebo {
    fn definition(&self) -> Definition<'_> {
        Definition::custom(SourceManifest {
            id: "org.nextreader.tr.novebo".into(),
            name: "Novebo".into(),
            lang: "tr".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![BASE.into()],
            supports_latest: true,
            description: "Novebo".into(),
        })
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![CHAPTER_HTML.required(), HTML_ROWS.required()]
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing::latest()]
    }

    fn page_actions(&self) -> Vec<Action> {
        vec![Action::BookDetails]
    }

    fn request(
        &self,
        _: &Definition<'_>,
        action: Operation<'_>,
    ) -> Result<HostHttpRequest, String> {
        let url = match action {
            Operation::Catalog(browse, page, []) if (1..=100).contains(&page) => {
                let offset = page - 1;
                match browse {
                    Browse::Listing("latest") => format!("{BASE}/all-books?page={offset}"),
                    Browse::Search(s) if !s.trim().is_empty() && s.len() <= 1024 => {
                        let query = encode_query_component(s.trim());
                        format!("{BASE}/search?result={query}&page={offset}")
                    }
                    _ => return Err(INVALID.into()),
                }
            }
            Operation::Details(key) | Operation::Chapters(key, None | Some(1))
                if slug(key).is_some() =>
            {
                key.to_owned()
            }
            Operation::Chapters(key, Some(page @ 2..=100)) if slug(key).is_some() => {
                format!("{}?page=0%2C{}", key.trim_end_matches('/'), page - 1)
            }
            Operation::Content(key)
                if document(BASE, key) && key.starts_with("https://novebo.com/chapter/") =>
            {
                key.to_owned()
            }
            _ => return Err(INVALID.into()),
        };
        let mut request = HostHttpRequest::get(url);
        request.use_cookies = false;
        request.allow_redirects = false;
        Ok(request)
    }

    fn parse_catalog(
        &self,
        def: &Definition<'_>,
        _: Browse<'_>,
        page: u32,
        _: &[FilterValue],
        response: &HostHttpResponse,
    ) -> Result<BookPage, String> {
        let doc = Node::parse(&response.body)?;
        let grid = Grid {
            row: "a[title][href*='/book/']",
            anchor: "",
            title: "",
            use_title_attr: true,
            cover: "img",
        };
        let mut books = grid.books(def, &doc, &response.final_url)?;
        books.retain(|b| slug(&b.key).is_some());
        let has_next_page =
            !books.is_empty() && page < 100 && doc.select_first("a[rel=next]")?.is_some();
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
        let doc = Node::parse(&response.body)?;
        let cover_url = doc
            .select_first("meta[property='og:image']")?
            .and_then(|n| n.attr("content"))
            .and_then(|v| def.link(BASE, v.trim(), Use::Cover).ok());
        let description = doc
            .select_first("meta[name=description]")?
            .and_then(|n| n.attr("content"));
        let status = match novel::text(&doc, ".book-status")?
            .map(|v| v.to_lowercase())
            .as_deref()
        {
            Some("devam ediyor") => Some("Ongoing".into()),
            Some("tamamlandı") => Some("Completed".into()),
            _ => None,
        };
        let genres = texts(&doc, ".tags a")?
            .into_iter()
            .map(|s| s.trim_start_matches('#').to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        Ok(BookDetails {
            key: key.into(),
            title: novel::text(&doc, "h1")?.ok_or(INVALID)?,
            author: novel::text(&doc, ".author a")?,
            genres,
            description,
            cover_url,
            status,
        })
    }

    fn parse_chapters(
        &self,
        def: &Definition<'_>,
        key: &str,
        page: Option<u32>,
        response: &HostHttpResponse,
    ) -> Result<ChapterPage, String> {
        let page = page.unwrap_or(1);
        let prefix = format!("{BASE}/chapter/{}/", slug(key).ok_or(INVALID)?);
        let mut chapters = Vec::new();
        let mut seen = BTreeSet::new();
        let fields = [
            (".ct a[href]", "href"),
            (".ct a[href]", ""),
            (".cc", ""),
            (".purchasable", ""),
        ];
        let rows =
            utilities::html_rows(&response.body, ".book-chapters .chapters", &fields, 10_000)?;
        let mut paid_only = !rows.is_empty();
        for row in rows {
            let [Some(href), Some(name), label, paid] = row.as_slice() else {
                paid_only = false;
                continue;
            };
            let url = def.link(key, href.trim(), Use::Page)?;
            if !url.starts_with(&prefix) {
                paid_only = false;
                continue;
            }
            if paid.is_some() {
                continue;
            }
            paid_only = false;
            if name.trim().is_empty() || !seen.insert(url.clone()) {
                continue;
            }
            let n = label.as_deref().unwrap_or_default().trim();
            let title = if n.is_empty() {
                name.trim().into()
            } else {
                format!("Bölüm {n}: {}", name.trim())
            };
            let number = n
                .replace(',', ".")
                .parse::<f32>()
                .ok()
                .filter(|n| n.is_finite());
            chapters.push(ChapterItem {
                key: url,
                title,
                number,
                date_upload: None,
            });
        }
        let doc = Node::parse(&response.body)?;
        let next = doc.select_first(".book-chapters a[rel=next]")?;
        if let Some(link) = &next {
            let href = link.attr("href").ok_or(INVALID)?;
            let target = def
                .link(key, href.trim(), Use::Page)?
                .replace("%2C", ",")
                .replace("%2c", ",");
            let (path, query) = target.split_once('?').ok_or(INVALID)?;
            if path.trim_end_matches('/') != key.trim_end_matches('/')
                || query != format!("page=0,{page}")
            {
                return Err(INVALID.into());
            }
            if page >= 100 {
                return Err("source.limit".into());
            }
        }
        if chapters.is_empty() {
            // A valid paid-only tail must not discard earlier free chapters.
            // A missing continuation is a failed refresh, even with a pager.
            if paid_only && page == 1 && next.is_none() {
                return Err("source.subscription".into());
            }
            if !paid_only && (page != 1 || next.is_none()) {
                return Err("source.unavailable".into());
            }
        }
        Ok(ChapterPage {
            chapters,
            has_next_page: next.is_some(),
        })
    }

    fn parse_content(
        &self,
        _: &Definition<'_>,
        key: &str,
        response: &HostHttpResponse,
    ) -> Result<Vec<ChapterPageContent>, String> {
        public_article(
            &response.body,
            &["div.chapter", ".chapter-content", ".text-content"],
            key,
            BASE,
        )
    }
}

fn slug(key: &str) -> Option<&str> {
    let path = key
        .strip_prefix("https://novebo.com/book/")?
        .trim_end_matches('/');
    (!path.is_empty() && !path.contains(['/', '#', '?'])).then_some(path)
}

export_extended_source!(Factory<Novebo>, ireader_ids = [33619062789468770]);
