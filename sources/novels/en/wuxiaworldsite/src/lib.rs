// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// Adapted from IReader-extensions, sources/en/wuxiaworldsite (WuxiaWorld.kt).

use nextreader_source_sdk::{
    capabilities::{CHAPTER_HTML, Capability, DATES, HTML_ROWS},
    export_extended_source,
    host::html::Node,
    page::Action,
    protocol::{
        BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterValue, HostHttpRequest,
        HostHttpResponse, Listing, SourceManifest,
    },
    simple::encode_query_component,
};
use nextreader_template_madara::{self as madara, Profile};
use nextreader_template_serial_fiction::{Grid, document};
use nextreader_template_simple_html::factory::{Browse, Definition, Factory, Operation, Site};

const BASE: &str = "https://wuxiaworld.site";
const INVALID: &str = "source.invalid_response";
impl Profile for WuxiaWorld {
    const ID: &'static str = "org.nextreader.en.wuxiaworldsite";
    const NAME: &'static str = "WuxiaWorld.site";
    const LANGUAGE: &'static str = "en";
    const ORIGIN: &'static str = BASE;
    const INDEX: madara::Index = madara::Index::PerBook;
    const BOOK_POST_FALLBACK: bool = true;
    const HEADING: &'static str =
        "div.read-container .reading-content h3, #chapter-heading, .reading-content .text-center";
}

#[derive(Default)]
pub struct WuxiaWorld;

impl Site for WuxiaWorld {
    fn definition(&self) -> Definition<'_> {
        Definition::custom(SourceManifest {
            id: "org.nextreader.en.wuxiaworldsite".into(),
            name: "WuxiaWorld.site".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![BASE.into()],
            supports_latest: true,
            description: "WuxiaWorld.site".into(),
        })
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CHAPTER_HTML.optional(),
            HTML_ROWS.optional(),
            DATES.optional(),
        ]
    }

    fn listings(&self) -> Vec<Listing> {
        vec![Listing::latest(), Listing::popular()]
    }

    fn page_actions(&self) -> Vec<Action> {
        vec![Action::BookDetails, Action::Chapters]
    }

    fn chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        if !book(key) || !matches!(page, None | Some(1)) {
            return Err(INVALID.into());
        }
        madara::Madara(Self).chapters(key, page)
    }

    fn request(
        &self,
        def: &Definition<'_>,
        action: Operation<'_>,
    ) -> Result<HostHttpRequest, String> {
        let url = match action {
            Operation::Catalog(Browse::Search(s), 1, _)
                if !s.trim().is_empty() && s.len() <= 512 =>
            {
                let query = encode_query_component(s.trim());
                format!("{BASE}/?s={query}&post_type=wp-manga&op=&author=&artist=&release=&adult=")
            }
            Operation::Catalog(Browse::Listing(id), page @ 1..=100, []) => {
                let sort = match id {
                    "latest" => "",
                    "popular" => "views",
                    _ => return Err(INVALID.into()),
                };
                let mut url = format!("{BASE}/novels-list/page/{page}/");
                if !sort.is_empty() {
                    url.push_str(&format!("?m_orderby={sort}"));
                }
                url
            }
            Operation::Details(key) if book(key) => key.to_owned(),
            Operation::Chapters(key, None | Some(1)) if book(key) => {
                return madara::Madara(Self).request(def, action);
            }
            Operation::Content(key)
                if document(BASE, key)
                    && key
                        .strip_prefix("https://wuxiaworld.site/novel/")
                        .is_some_and(|s| s.trim_end_matches('/').contains('/')) =>
            {
                key.to_owned()
            }
            _ => return Err(INVALID.into()),
        };
        let mut req = HostHttpRequest::get(url);
        req.use_cookies = false;
        req.allow_redirects = false;
        Ok(req)
    }

    fn parse_catalog(
        &self,
        def: &Definition<'_>,
        browse: Browse<'_>,
        page: u32,
        _: &[FilterValue],
        response: &HostHttpResponse,
    ) -> Result<BookPage, String> {
        let doc = Node::parse(&response.body)?;
        let search = matches!(browse, Browse::Search(_));
        let grid = Grid {
            row: if search {
                "div.c-tabs-item__content"
            } else {
                "div.page-item-detail"
            },
            anchor: if search {
                "div.post-title h3.h4 a"
            } else {
                "h3.h5 a"
            },
            title: "",
            use_title_attr: false,
            cover: "img",
        };
        let mut books = grid.books(def, &doc, &response.final_url)?;
        books.retain(|b| book(&b.key));
        let has_next_page = !search
            && !books.is_empty()
            && page < 100
            && doc.select_first("div.nav-previous > a")?.is_some();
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
        madara::details::<Self>(def, key, response)
    }

    fn parse_chapters(
        &self,
        def: &Definition<'_>,
        key: &str,
        page: Option<u32>,
        response: &HostHttpResponse,
    ) -> Result<ChapterPage, String> {
        madara::chapter_rows::<Self>(def, key, page.unwrap_or(1), response)
    }

    fn parse_content(
        &self,
        _: &Definition<'_>,
        key: &str,
        response: &HostHttpResponse,
    ) -> Result<Vec<ChapterPageContent>, String> {
        let mut pages = madara::content::<Self>(key, &response.body)?;
        for page in &mut pages {
            if let ChapterPageContent::Text { text } = page {
                *text = text
                    .replace("Read latest Chapters at Wuxia World . Site Only", "")
                    .replace("Come and read on our website wuxia worldsite. Thanks", "")
                    .trim()
                    .to_owned();
            }
        }
        pages.retain(|page| !matches!(page, ChapterPageContent::Text { text } if text.is_empty()));
        if pages.is_empty() {
            return Err("source.unavailable".into());
        }
        Ok(pages)
    }
}

fn book(key: &str) -> bool {
    document(BASE, key)
        && key
            .strip_prefix("https://wuxiaworld.site/novel/")
            .is_some_and(|s| !s.is_empty() && !s.trim_end_matches('/').contains('/'))
}

export_extended_source!(Factory<WuxiaWorld>, ireader_ids = [17, 2450173456282426491]);
