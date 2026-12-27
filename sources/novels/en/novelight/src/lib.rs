// Adapted from IReader-extensions, sources/en/novelight.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use nextreader_source_sdk::{
    capabilities::{COOKIES, CSRF, HTTP_V2},
    export_extended_source,
};
use nextreader_template_novel_pages::*;
use nextreader_template_simple_html::factory::Factory;

const ORIGIN: &str = "https://novelight.net";
const SORTS: &[&str] = &[
    "Popularity",
    "Latest Update",
    "Publication Date",
    "Title (A-Z)",
];

#[derive(Default)]
pub struct Novelight;

impl Site for Novelight {
    fn definition(&self) -> Definition<'_> {
        Definition::custom(SourceManifest {
            id: "org.nextreader.en.novelight".into(),
            name: "Novelight".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![ORIGIN.into()],
            supports_latest: true,
            description: "Read novels from Novelight.".into(),
        })
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CHAPTER_HTML.optional(),
            HTML_ROWS.optional(),
            HTTP_V2.optional(),
            COOKIES.optional(),
            CSRF.optional(),
        ]
    }

    fn page_actions(&self) -> Vec<Action> {
        vec![Action::BookDetails, Action::Chapters]
    }

    fn listings(&self) -> Vec<Listing> {
        vec![
            Listing {
                id: "popular".into(),
                label: "Popularity".into(),
            },
            Listing {
                id: "latest".into(),
                label: "Latest Update".into(),
            },
            Listing {
                id: "published".into(),
                label: "Publication Date".into(),
            },
            Listing {
                id: "title".into(),
                label: "Title (A-Z)".into(),
            },
        ]
    }

    fn filters(&self) -> Vec<FilterDef> {
        vec![select("sort", "Sort By", SORTS)]
    }

    fn list(&self, id: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if !matches!(id, "popular" | "latest" | "published" | "title") {
            return Err(UNSUPPORTED.into());
        }
        self.browse(id, page, "", filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if query.len() > 1024 {
            return Err(LIMIT.into());
        }
        self.browse("popular", page, query.trim(), filters)
    }

    fn request(
        &self,
        _def: &Definition<'_>,
        action: Operation<'_>,
    ) -> Result<HostHttpRequest, String> {
        let key = match action {
            Operation::Details(key) | Operation::Content(key) => key,
            Operation::Chapters(key, None | Some(1)) => key,
            _ => return Err(UNSUPPORTED.into()),
        };
        Ok(request(&public_key(ORIGIN, key)?, None))
    }

    fn parse_details(
        &self,
        def: &Definition<'_>,
        key: &str,
        response: &HostHttpResponse,
    ) -> Result<BookDetails, String> {
        let doc = Node::parse(&response.body)?;
        let mut details = BookDetails {
            key: key.into(),
            title: text(&doc, "h1")?.ok_or(INVALID)?,
            cover_url: cover(def, &doc, key, ".poster > img")?,
            description: text(&doc, "section.text-info.section > p")?,
            author: None,
            genres: Vec::new(),
            status: None,
        };
        for item in doc.select("div.mini-info > .item")? {
            match text(&item, ".sub-header")?.as_deref() {
                Some("Author") => details.author = text(&item, "div.info")?,
                Some("Genres") => details.genres = texts(&item, "div.info a")?,
                Some("Status") => {
                    if let Some(value) = text(&item, "div.info")? {
                        details.status = if value.eq_ignore_ascii_case("releasing") {
                            status("ongoing")
                        } else {
                            status(&value).or(details.status)
                        };
                    }
                }
                Some("Translation")
                    if details.status.is_none()
                        && text(&item, "div.info")?
                            .is_some_and(|s| s.eq_ignore_ascii_case("ongoing")) =>
                {
                    details.status = status("ongoing");
                }
                _ => {}
            }
        }
        Ok(details)
    }

    fn chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        let page = page.unwrap_or(1);
        if !(1..=100).contains(&page) {
            return Err(LIMIT.into());
        }
        let response = self
            .definition()
            .response(self, Operation::Chapters(key, None))?;
        let doc = Node::parse(&response.body)?;
        let pages = page_count(&doc, &response.body)?;
        if page > pages {
            return Err(INVALID.into());
        }
        if pages == 1 {
            match chapter_rows(&response.body) {
                Err(e) if e == UNAVAILABLE => {}
                result => return result,
            }
        }

        let book = public_id(&doc, "const OBJECT_BY_COMMENT")?;
        let url = format!("{ORIGIN}/book/ajax/chapter-pagination?book_id={book}&page={page}");
        let payload = self.ajax(&response.final_url, &url, Csrf::Query)?;
        let mut result = chapter_rows(payload["html"].as_str().ok_or(INVALID)?)?;
        // IReader walks the pages backwards, then reverses the entire list.
        // The host requests ascending pages, so reverse only this page's rows.
        result.chapters.reverse();
        result.has_next_page = page < pages;
        Ok(result)
    }

    fn parse_chapters(
        &self,
        _def: &Definition<'_>,
        _key: &str,
        _page: Option<u32>,
        response: &HostHttpResponse,
    ) -> Result<ChapterPage, String> {
        // Reader-provided HTML must never initiate a session or publish a partial index.
        let doc = Node::parse(&response.body)?;
        if page_count(&doc, &response.body)? > 1 {
            return Err("page.incomplete".into());
        }
        chapter_rows(&response.body)
    }

    fn parse_content(
        &self,
        _def: &Definition<'_>,
        key: &str,
        response: &HostHttpResponse,
    ) -> Result<Vec<Part>, String> {
        let doc = Node::parse(&response.body)?;
        check_access(&doc)?;
        let mut html = String::new();
        for node in doc.select("div.chapter-content p, article p")? {
            if node.text().trim().is_empty() {
                continue;
            }
            let fragment = node.outer_html();
            if html.len() + fragment.len() > 2 * 1024 * 1024 {
                return Err(LIMIT.into());
            }
            html.push_str(&fragment);
        }
        prose(&html, key, ORIGIN, ".advertisment")
    }

    fn content(&self, key: &str) -> Result<Vec<Part>, String> {
        let def = self.definition();
        let response = def.response(self, Operation::Content(key))?;
        match self.parse_content(&def, key, &response) {
            Err(e) if e == UNAVAILABLE => {}
            result => return result,
        }
        if !response.final_url.contains("/chapter/") {
            return Err(UNSUPPORTED.into());
        }
        let chapter = public_id(&Node::parse(&response.body)?, "const CHAPTER_ID")?;
        let url = format!("{ORIGIN}/book/ajax/read-chapter/{chapter}");
        let payload = self.ajax(&response.final_url, &url, Csrf::Cookie)?;
        let content = payload["content"].as_str().ok_or(INVALID)?;
        let document = Node::parse(content)?;
        check_access(&document)?;
        let class = match &payload["class"] {
            Value::Null => "",
            Value::String(class) => class.trim(),
            _ => return Err(INVALID.into()),
        };
        if class.is_empty() {
            return prose(content, key, ORIGIN, ".advertisment");
        }
        if class.len() > 128
            || !class
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
        {
            return Err(INVALID.into());
        }
        let matches = document.select(&format!(r#"[class~="{class}"]"#))?;
        let [body] = matches.as_slice() else {
            return Err(INVALID.into());
        };
        prose(&body.outer_html(), key, ORIGIN, ".advertisment")
    }
}

const CHAPTER_LINK: &str = "a[href*='/chapter/']";

fn chapter_rows(html: &str) -> Result<ChapterPage, String> {
    let mut list = Vec::new();
    let mut locked = false;
    for row in rows(
        html,
        CHAPTER_LINK,
        &[
            ("", "href"),
            (".title", ""),
            (".cost", ""),
            ("", "data-locked"),
            ("", "data-free"),
            ("", "class"),
        ],
        10000,
    )? {
        if !cell(&row, 2).is_empty()
            || !matches!(cell(&row, 3), "" | "false")
            || !matches!(cell(&row, 4), "" | "true")
            || cell(&row, 5)
                .split_ascii_whitespace()
                .any(|c| matches!(c, "locked" | "chapter-locked"))
        {
            locked = true;
            continue;
        }
        let title = clean(cell(&row, 1)).unwrap_or_else(|| "Chapter".into());
        list.push(chapter(public_key(ORIGIN, cell(&row, 0))?, title));
    }
    if list.is_empty() && locked {
        return Err(PAID.into());
    }
    chapters(list, false)
}

fn page_count(doc: &Node, html: &str) -> Result<u32, String> {
    if doc.select_first(".paywall, .post-password-form")?.is_some() {
        return Err(PAID.into());
    }
    if !html.contains("const OBJECT_BY_COMMENT") {
        return Ok(1);
    }
    for option in doc.select("option[value]")?.into_iter().rev() {
        let Some(value) = option.attr("value") else {
            continue;
        };
        if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) {
            return value
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=100).contains(n))
                .ok_or_else(|| LIMIT.into());
        }
    }
    Ok(1)
}

fn check_access(doc: &Node) -> Result<(), String> {
    if doc
        .select_first(
            ".chapter-locked, .chapter-protected, .post-password-form, .paywall, .cost, \
             [data-preview], [data-locked=true], [data-free=false]",
        )?
        .is_some()
    {
        return Err(PAID.into());
    }
    Ok(())
}

// Read only the selected page's numeric declaration. The host owns CSRF.
fn public_id(doc: &Node, name: &str) -> Result<u64, String> {
    let mut found = None;
    for script in doc.select("script:not([src])")? {
        let script = script.outer_html();
        let body = script
            .split_once('>')
            .and_then(|(_, body)| body.strip_suffix("</script>"))
            .ok_or(INVALID)?;
        for line in body.split([';', '\r', '\n']) {
            let Some((field, value)) = line.split_once('=') else {
                continue;
            };
            if field.trim() != name {
                continue;
            }
            let value = value.trim();
            let digits = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            if !digits.bytes().all(|b| b.is_ascii_digit()) || found.is_some() {
                return Err(INVALID.into());
            }
            let id = digits
                .parse::<u64>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or(INVALID)?;
            found = Some(id);
        }
    }
    found.ok_or_else(|| UNSUPPORTED.into())
}

impl Novelight {
    fn ajax(&self, page: &str, url: &str, csrf: Csrf) -> Result<Value, String> {
        if page.contains(['?', '#']) {
            return Err(DENIED.into());
        }
        if !HTTP_V2.supported() || !COOKIES.supported() || !CSRF.supported() {
            return Err(UNSUPPORTED.into());
        }
        parse(&session_get(self, page, url, csrf)?)
    }

    fn browse(
        &self,
        id: &str,
        page: u32,
        query: &str,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if !(1..=100).contains(&page) {
            return Err(LIMIT.into());
        }
        let initial = match id {
            "latest" => 1,
            "published" => 2,
            "title" => 3,
            _ => 0,
        };
        let [sort] = selections(filters, [("sort", SORTS, initial)])?;
        let url = if query.is_empty() {
            let order = ["popularity", "-time_updated", "-time_created", "title"][sort];
            format!("{ORIGIN}/catalog/?ordering={order}&page={page}")
        } else {
            let mut url = format!("{ORIGIN}/catalog/?search={}", encode(query));
            if page > 1 {
                url.push_str(&format!("&page={page}"));
            }
            url
        };
        let html = get(self, &url)?;
        let list = cards(
            &self.definition(),
            &html,
            &url,
            "a.item",
            "",
            "div.title",
            Some(("img", "src")),
        )?;
        let more = page < 100
            && Node::parse(&html)?
                .select_first("a.next, a[rel=next]")?
                .is_some();
        books(list, more)
    }
}

export_extended_source!(Factory<Novelight>, ireader_ids = [80, 4811723336535255643]);
