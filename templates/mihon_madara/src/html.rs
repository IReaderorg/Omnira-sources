use super::*;
use std::collections::BTreeSet;

pub fn document(body: &str) -> ResultOf<Node> {
    let doc = Node::parse(body)?;
    if doc
        .select_first("#challenge-form, #cf-challenge-running, #cf-chl-widget, .cf-turnstile")?
        .is_some()
    {
        return Err("source.verification".into());
    }
    if doc.select_first(".content-blocked, .login-required, .reading-content .mgcr-access-card, div.mp-lock, .post-password-form, .tuhaf-lock, .mhcl-lock-box, .mkjp-ea-lock, section.kvp-lock")?.is_some() {
        return Err("source.authentication".into());
    }
    if doc.select_first("#chapter-protector-data, canvas.protected-chapter-canvas, .reading-content .chapter-locked, .mkjp-tool-warning, [data-reader-progressive]")?.is_some() {
        return Err(DENIED.into());
    }
    // Turkish upper-case I in YAPIN is the dotless ı, unlike English lowercasing.
    if text(&doc, "title")?.is_some_and(|v| {
        v.replace('İ', "i")
            .replace('I', "ı")
            .to_lowercase()
            .contains("giriş yapın")
    }) {
        return Err("source.authentication".into());
    }
    Ok(doc)
}

pub fn text(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    if selector.is_empty() {
        return Ok(None);
    }
    Ok(node
        .select_first(selector)?
        .map(|x| x.text().trim().to_owned())
        .filter(|s| !s.is_empty()))
}

pub fn values(node: &Node, selector: &str) -> ResultOf<Vec<String>> {
    if selector.is_empty() {
        return Ok(vec![]);
    }
    Ok(node
        .select(selector)?
        .into_iter()
        .map(|x| x.text().trim().to_owned())
        .filter(|v| !v.is_empty() && !matches!(v.as_str(), "Updating" | "Atualizando" | "N/A"))
        .collect())
}

pub fn paragraph(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    let Some(block) = node.select_first(selector)? else {
        return Ok(None);
    };
    let lines = values(&block, "p, li")?;
    let value = if lines.is_empty() {
        block.text().trim().to_owned()
    } else {
        lines.join("\n\n")
    };
    Ok((!value.is_empty()).then_some(value))
}

pub fn attr(node: &Node, selector: &str, name: &str) -> ResultOf<Option<String>> {
    Ok(node
        .select_first(selector)?
        .and_then(|x| x.attr(name))
        .filter(|s| !s.trim().is_empty()))
}

pub fn origin(url: &str) -> ResultOf<&str> {
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|v| v.split_once('/'))
        .ok_or(DENIED)?;
    if url.len() > 4096
        || path.is_empty()
        || host.is_empty()
        || host.contains(['@', '?', ':'])
        || url.contains(['\\', '#'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(DENIED.into());
    }
    Ok(&url[..8 + host.len()])
}

pub fn absolute(base: &str, href: &str) -> ResultOf<String> {
    let raw = href.trim();
    if raw.is_empty() || raw.starts_with('#') || raw.contains('\\') {
        return Err(DENIED.into());
    }
    let url = if raw.starts_with("https://") {
        raw.to_owned()
    } else if raw.starts_with("//") {
        format!("https:{raw}")
    } else if raw.starts_with('/') {
        format!("{}{raw}", origin(&format!("{base}/"))?)
    } else {
        utilities::join(base, raw)?
    };
    origin(&url)?;
    Ok(url)
}

pub const LAZY: &[&str] = &[
    "data-src",
    "data-lazy-src",
    "data-lzl-src",
    "data-cfsrc",
    "data-manga-src",
    "srcset",
    "src",
];
// Madara.getSrcSetImage accepts fractional densities and keeps the first
// candidate at the best size. The caller still validates the selected URL.
pub(super) fn srcset(raw: &str) -> Option<&str> {
    let mut fallback = None;
    let mut best = None;
    for item in raw.split(',') {
        let mut parts = item.split_whitespace();
        let Some(url) = parts.next() else { continue };
        fallback = fallback.max(Some(url));
        let Some(size) = parts.next().and_then(|s| s.strip_suffix(['w', 'x'])) else {
            continue;
        };
        if parts.next().is_some()
            || size.starts_with('.')
            || size.ends_with('.')
            || !size.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            continue;
        }
        if let Ok(value) = size.parse::<f32>()
            && value.is_finite()
            && best.is_none_or(|(previous, _)| value > previous)
        {
            best = Some((value, url));
        }
    }
    best.map(|(_, url)| url).or(fallback)
}

pub fn image(node: &Node, base: &str, attrs: &[&str]) -> ResultOf<String> {
    for &name in attrs {
        if let Some(raw) = node.attr(name).filter(|v| !v.trim().is_empty()) {
            let src = if matches!(name, "srcset" | "data-srcset") {
                srcset(&raw).ok_or(INVALID)?
            } else {
                raw.trim()
            };
            return absolute(base, src);
        }
    }
    Err(INVALID.into())
}

pub fn cover(site: &Site, doc: &Node, selector: &str, base: &str) -> ResultOf<Option<String>> {
    cover_for(site, doc, selector, base, false)
}

pub(crate) fn cover_for(
    site: &Site,
    doc: &Node,
    selector: &str,
    base: &str,
    archive: bool,
) -> ResultOf<Option<String>> {
    if !archive
        && matches!(site.provider(), "nonafansub" | "hentaitecanet" | "kensscan")
        && let Some(meta) = attr(doc, "meta[property='og:image']", "content")?
        && let Ok(url) = absolute(base, &meta)
        && let Some(url) = site.catalog_cover(url)
    {
        return Ok(Some(url));
    }
    let preferred = if archive && site.provider() == "gedecomix" {
        doc.select_first("img:not([data-eio])")?
    } else {
        None
    };
    let Some(node) = preferred.or(doc.select_first(selector)?) else {
        return Ok(None);
    };
    let attrs: &[&str] = if site.id.ends_with(".jellycomics") {
        &["data-bg", "data-src", "src"]
    } else if matches!(site.provider(), "manhuarm" | "mangamtl") {
        &["data-src", "data-lazy-src", "src"]
    } else if site.id.ends_with(".zinmangaart") {
        &["data-backup", "data-src", "src"]
    } else {
        LAZY
    };
    Ok(routes::artwork(site, &node, base, attrs)
        .ok()
        .and_then(|u| routes::thumbnail(site, u, archive)))
}

pub(crate) fn reader_images(reader: &impl Reader, site: &Site, key: &str) -> ResultOf<Vec<String>> {
    if !site.indonesian_zmanga() || site.provider() == "mangapoi" {
        return reader.images(site, key);
    }
    // ZManga.pageListParse decodes escaped slashes in lazy reader URLs.
    // Leave other escapes invalid and keep MangaPoi's data-src parser.
    let doc = site.get(key)?;
    let nodes = doc.select("div.reader-area img:not(noscript img)")?;
    if nodes.is_empty() {
        return Err(INVALID.into());
    }
    if nodes.len() > 1024 {
        return Err(LIMIT.into());
    }
    nodes
        .iter()
        .map(|node| {
            let raw = node
                .attr("data-lazy-src")
                .filter(|v| !v.trim().is_empty())
                .or_else(|| node.attr("src"))
                .ok_or(INVALID)?;
            absolute(key, &raw.trim().replace("\\/", "/"))
        })
        .collect()
}

pub fn images(doc: &Node, base: &str, selector: &str, attrs: &[&str]) -> ResultOf<Vec<String>> {
    let nodes = doc.select(selector)?;
    if nodes.is_empty() {
        return Err(INVALID.into());
    }
    if nodes.len() > 1024 {
        return Err(LIMIT.into());
    }
    nodes.iter().map(|node| image(node, base, attrs)).collect()
}

pub fn cards(
    site: &Site,
    doc: &Node,
    url: &str,
    rows: &str,
    link: &str,
    thumb: &str,
) -> ResultOf<Vec<BookItem>> {
    let mut books = Vec::new();
    let mut seen = BTreeSet::new();
    let clean = preferences::clean_titles(site, true);
    for row in doc.select(rows)? {
        let node = row.select_first(link)?;
        let anchor = node.as_ref().unwrap_or(&row);
        let Some(href) = anchor.attr("href") else {
            continue;
        };
        let href = if site.uses_archive_paths() {
            // A fragment selects a section of the same work. Keep the
            // ordinary origin and path checks, including query rejection.
            href.trim().split('#').next().unwrap_or_default()
        } else {
            &href
        };
        if href.starts_with('#') || href.is_empty() {
            continue;
        }
        let key = match site.series_link(url, href) {
            Err(_) if site.provider() == "fastestmanga" => continue,
            result => result?,
        };
        let title = match link {
            ".post-title a, a.mq-card-story" => text(anchor, "h3")?,
            "a[href*='/porncomic/']" | "a" | "a[href]" => {
                anchor.attr("title").filter(|v| !v.trim().is_empty())
            }
            "a.comic-block-link" => text(&row, "h3.comic-block-title")?,
            "a.acard, .post-title a" => text(&row, ".ac-t")?,
            _ => None,
        }
        .unwrap_or_else(|| anchor.text().trim().to_string());
        let identity = if site.uses_archive_paths() {
            key.trim_end_matches('/')
        } else {
            &key
        };
        if title.is_empty() || !seen.insert(identity.to_owned()) {
            continue;
        }
        let title = if clean {
            preferences::strip_version(&title)
        } else {
            title
        };
        books.push(BookItem {
            key,
            title,
            author: None,
            cover_url: cover_for(site, &row, thumb, url, true)?,
        });
    }
    Ok(books)
}

pub struct ChapterRows<'a> {
    pub row: &'a str,
    pub link: &'a str,
    pub title: &'a str,
    pub date: &'a str,
}

impl ChapterRows<'_> {
    pub fn parse(&self, site: &Site, doc: &Node, book: &str) -> ResultOf<Vec<ChapterItem>> {
        self.parse_at(site, doc, book, None)
    }

    pub fn parse_response(
        &self,
        site: &Site,
        doc: &Node,
        book: &str,
        response: &HostHttpResponse,
    ) -> ResultOf<Vec<ChapterItem>> {
        self.parse_at(site, doc, book, dates::reference(response).as_deref())
    }

    pub(crate) fn parse_at(
        &self,
        site: &Site,
        doc: &Node,
        book: &str,
        reference: Option<&str>,
    ) -> ResultOf<Vec<ChapterItem>> {
        let mut rows = Vec::new();
        let mut dates = Vec::new();
        let mut seen = BTreeSet::new();
        let mut posted = std::collections::BTreeMap::new();
        if site.provider() == "battleinfivesecondsaftermeeting" {
            for item in doc.select(".chapter-item")? {
                if let Some(href) = attr(&item, "a", "href")?
                    && let Some(date) = text(&item, ".post-on")?
                {
                    let url = absolute(book, &href)?;
                    if let Ok(path) = site.path(&url) {
                        posted.insert(path.to_owned(), date);
                    }
                }
            }
        }
        let hide_scheduled = preferences::hide_scheduled(site);
        for item in doc.select(self.row)? {
            if hide_scheduled
                && item
                    .attr("class")
                    .is_some_and(|v| v.split_whitespace().any(|c| c == "scheduled"))
            {
                continue;
            }
            if item
                .select_first(".fa-lock, .chapter-locked, .chapter-protected, a.locked, a.premium")?
                .is_some()
                || item.attr("class").is_some_and(|c| {
                    c.split_whitespace().any(|v| {
                        matches!(
                            v,
                            "locked"
                                | "mp-locked"
                                | "chapter-locked"
                                | "premium"
                                | "premium-block"
                                | "kvp-row--locked"
                                | "vip-permission"
                        )
                    })
                })
            {
                continue;
            }
            let link = if self.link.is_empty() {
                None
            } else {
                item.select_first(self.link)?
            };
            if !self.link.is_empty() && link.is_none() && item.attr("href").is_none() {
                continue;
            }
            let anchor = link.as_ref().unwrap_or(&item);
            let Some(href) = anchor.attr("href") else {
                continue;
            };
            let href = href.trim();
            if href.is_empty() || href.starts_with('#') || href.starts_with("javascript:") {
                continue;
            }
            let href = if site.uses_chapter_slugs() || site.indonesian_zmanga() {
                href.split('#').next().unwrap_or_default()
            } else {
                href
            };
            let key = if site.provider() == "fastestmanga" {
                site.series_link(book, href)?
            } else {
                absolute(book, href)?
            };
            let path = site.path(&key)?;
            let parent = site.path(book)?;
            let identity = if site.uses_chapter_slugs() {
                // Upstream MadaraBase.chapterFromElement binds the slug to
                // mangaPath. Ignore unrelated work links in mixed lists.
                if path.rsplit_once('/').map(|(work, _)| work) != Some(parent) {
                    continue;
                }
                path
            } else if site.indonesian_zmanga() {
                // ZManga lists chapter permalinks outside the series directory.
                path
            } else {
                &key
            };
            if path == parent || !seen.insert(identity.to_owned()) {
                continue;
            }
            let title = text(&item, self.title)?.unwrap_or_else(|| anchor.text().trim().to_owned());
            if title.is_empty() {
                return Err(INVALID.into());
            }
            let date = match site.provider() {
                "merlinmanga" | "noindexscan" => attr(&item, "time[datetime]", "datetime")?,
                "battleinfivesecondsaftermeeting" => posted.remove(site.path(&key)?),
                "lunascans" | "goodtoon" => None,
                _ => attr(&item, "img:not(.thumb)", "alt")?.or(attr(&item, "span a", "title")?),
            };
            dates.push(dates::chapter_date(
                site,
                date.or(text(&item, self.date)?).unwrap_or_default(),
            ));
            rows.push(ChapterItem {
                key,
                title,
                date_upload: None,
                number: None,
            });
        }
        dates::assign(site, &mut rows, &dates, reference)?;
        Ok(rows)
    }
}

pub fn field<'a>(f: &'a [FilterValue], id: &str) -> &'a str {
    f.iter()
        .find(|x| x.id == id)
        .map(|x| x.value.trim())
        .unwrap_or("")
}

pub fn input(id: &str, label: &str) -> FilterDef {
    FilterDef::Text {
        id: id.into(),
        label: label.into(),
    }
}

pub fn slug(value: &str) -> ResultOf<&str> {
    if value.contains('/') || !super::valid_path(value) {
        return Err(INVALID.into());
    }
    Ok(value)
}

#[derive(Default)]
pub struct Form(String);

impl Form {
    pub fn add(&mut self, key: &str, value: &str) {
        if !self.0.is_empty() {
            self.0.push('&');
        }
        self.0.push_str(&encode(key));
        self.0.push('=');
        self.0.push_str(&encode(value));
    }

    pub fn body(self) -> String {
        self.0
    }

    pub fn url(self, base: &str) -> String {
        if self.0.is_empty() {
            base.into()
        } else {
            format!("{base}?{}", self.0)
        }
    }
}

pub fn post(url: &str, body: &str) -> HostHttpRequest {
    let mut req = HostHttpRequest::post(url, body);
    req.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    req.headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    req
}
