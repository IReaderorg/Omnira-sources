// Adapted from Keiyoushi lib-multisrc/madara/MadaraBase.kt, Apache-2.0.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum ChapterMode {
    MangaPage,
    MangaAjax,
    MangaAjaxPaginated,
    MangaAjaxQuery,
    AdminAjax,
    AdminAjaxGetChapters,
}

pub struct Madara {
    pub route: &'static str,
    pub html: bool,
    pub template: &'static str,
    pub size: usize,
    pub manga_only: bool,
    pub directory: &'static str,
    pub genre: &'static str,
    pub home_archive: bool,
    pub search_paging: bool,
    pub search_param: &'static str,
    pub order_param: &'static str,
    pub rows: &'static str,
    pub search_rows: &'static str,
    pub link: &'static str,
    pub next: &'static str,
    pub title: &'static str,
    pub author: &'static str,
    pub artist: &'static str,
    pub status: &'static str,
    pub summary: &'static str,
    pub cover: &'static str,
    pub genres: &'static str,
    pub tags: &'static str,
    pub mode: ChapterMode,
    pub page_param: &'static str,
    pub chapters: &'static str,
    pub chapter_link: &'static str,
    pub chapter_title: &'static str,
    pub chapter_date: &'static str,
    pub pages: &'static str,
}

/// Upstream MadaraBase.parsePages uses the first image per block. Extra
/// badges and noscript fallbacks in that block must not shift page numbers.
fn page_images(site: &Site, doc: &Node, base: &str) -> ResultOf<Vec<String>> {
    let blocks = doc.select(
        "div.page-break, li.blocks-gallery-item, .reading-content .text-left:not(:has(.blocks-gallery-item))",
    )?;
    if blocks.len() > 1024 {
        return Err(LIMIT.into());
    }
    let mut pages = Vec::with_capacity(blocks.len());
    for block in blocks {
        if let Some(img) = block.select_first("img")? {
            pages.push(routes::artwork(site, &img, base, LAZY)?);
        }
    }
    if pages.is_empty() {
        return Err(INVALID.into());
    }
    Ok(pages)
}

impl Default for Madara {
    fn default() -> Self {
        Self {
            route: "",
            html: false,
            template: "madara-core/content/content-archive",
            size: 25,
            manga_only: true,
            directory: "manga",
            genre: "manga-genre",
            home_archive: false,
            search_paging: true,
            search_param: "s",
            order_param: "m_orderby",
            rows: "div.page-item-detail, .manga__item, .c-tabs-item__content",
            search_rows: ".c-tabs-item__content",
            link: ".post-title a",
            next: "div.nav-previous, a.nextpostslink, #navigation-ajax",
            title: "div.post-title h3, div.post-title h1, #manga-title > h1",
            author: "div.author-content > a, div.manga-authors > a",
            artist: "div.artist-content > a",
            status: "div.summary-content",
            summary: "div.description-summary div.summary__content, div.summary_content div.post-content_item > h5 + div, div.summary_content div.manga-excerpt",
            cover: "div.summary_image img",
            genres: "div.genres-content a",
            tags: "div.tags-content a",
            mode: ChapterMode::MangaPage,
            page_param: "t",
            chapters: "li.wp-manga-chapter",
            chapter_link: "a",
            chapter_title: "",
            chapter_date: "span.chapter-release-date",
            pages: "div.page-break img, li.blocks-gallery-item img, .reading-content .text-left:not(:has(.blocks-gallery-item)) img",
        }
    }
}

pub(super) fn post_id(doc: &Node) -> ResultOf<String> {
    for (sel, key) in [
        ("[id^=manga-chapters-holder]", "data-id"),
        ("input.rating-post-id", "value"),
        ("a[data-post]", "data-post"),
        ("link[rel=shortlink]", "href"),
        ("#manga-reading-nav-head[data-id]", "data-id"),
    ] {
        if let Some(raw) = attr(doc, sel, key)? {
            let id = if key == "href" {
                raw.split(['?', '&'])
                    .find_map(|pair| pair.strip_prefix("p="))
                    .unwrap_or("")
            } else {
                raw.as_str()
            };
            if !id.is_empty() && id.len() <= 20 && id.bytes().all(|v| v.is_ascii_digit()) {
                return Ok(id.into());
            }
        }
    }
    Err(INVALID.into())
}

impl Madara {
    fn collect(
        &self,
        s: &Site,
        key: &str,
        mut info: Option<&mut EditionInfo>,
    ) -> ResultOf<Vec<ChapterItem>> {
        let requested = s.reader_url(key)?;
        let key = requested.as_str();
        if self.route == "dragontranslationorg" {
            return other::dragon_index(self, s, key, info);
        }
        let rows = ChapterRows {
            row: self.chapters,
            link: self.chapter_link,
            title: self.chapter_title,
            date: self.chapter_date,
        };
        if self.route == "mangasnosekai" {
            return Err(UNSUPPORTED.into());
        }
        let special = matches!(self.route, "cartoonporn" | "littletyrant" | "mangarama");
        let admin = matches!(
            self.mode,
            ChapterMode::AdminAjax | ChapterMode::AdminAjaxGetChapters
        );
        // Bind title and post ID to the same public document before loading fragments.
        let mut id = None;
        if special || admin || (info.is_some() && self.mode != ChapterMode::MangaPage) {
            let series = s.get(key)?;
            if let Some(data) = info.as_deref_mut() {
                data.series(self, s, &series)?;
            }
            match self.route {
                "cartoonporn" => return other::cartoon_index(s, key, &series),
                "littletyrant" => return other::tyrant(s, key, &rows, post_id, &series),
                "mangarama" => return other::ukrainian_chapters(s, key, &rows, &series),
                _ if admin => id = Some(post_id(&series)?),
                _ => {}
            }
        }
        let mut chapters = Vec::new();
        let mut seen = BTreeSet::new();
        let mut last = None;
        let mut skipped = None;
        for page in 1..=32 {
            let (doc, reference) = match self.index(s, key, page, id.as_deref()) {
                Err(e) if e == "source.removed" && page > 1 => break,
                other => other?,
            };
            if let Some(data) = info.as_deref_mut() {
                if self.mode == ChapterMode::MangaPage {
                    data.series(self, s, &doc)?;
                }
                data.index(self, s, &doc, key)?;
            }
            let batch = rows.parse_at(s, &doc, key, reference.as_deref())?;
            if self.mode == ChapterMode::MangaAjaxPaginated {
                if let Some(row) = batch.last() {
                    let tail = s.path(&row.key)?.rsplit('/').next().ok_or(INVALID)?;
                    // Ota's overlapping AJAX pages can share a tail but still
                    // contain older chapters. Stop only on a repeated tail
                    // with no new public entry.
                    if last.as_deref() == Some(tail)
                        && (s.id != "org.omnira.id.otascans"
                            || batch.iter().all(|item| seen.contains(&item.key)))
                    {
                        break;
                    }
                    last = Some(tail.to_owned());
                    skipped = None;
                } else {
                    // A nonempty page of unavailable entries is not the end of the archive.
                    // Compare only visible labels, never follow a locked link.
                    let items = doc.select(self.chapters)?;
                    if items.is_empty() {
                        break;
                    }
                    let tail = items.last().ok_or(INVALID)?.text();
                    let marker = (items.len(), tail.chars().take(256).collect::<String>());
                    if skipped.as_ref() == Some(&marker) {
                        break;
                    }
                    skipped = Some(marker);
                }
            }
            for mut row in batch {
                let part = s.path(&row.key)?.rsplit('/').next().ok_or(INVALID)?;
                row.key = match self.route {
                    "battleinfivesecondsaftermeeting" | "frierenonline" => {
                        format!("{}/manga/{part}/", s.base)
                    }
                    _ => format!("{}/{part}/", key.trim_end_matches('/')),
                };
                if self.route == "battleinfivesecondsaftermeeting" {
                    row.title = row
                        .title
                        .trim_start_matches("Battle in 5 Seconds After Meeting, ")
                        .into();
                }
                if self.route == "goodtoon" {
                    row.number = row
                        .title
                        .rsplit_once('화')
                        .and_then(|(v, _)| {
                            v.rsplit(|c: char| !c.is_ascii_digit() && c != '.').next()
                        })
                        .and_then(|v| v.parse::<f32>().ok())
                        .filter(|v| v.is_finite());
                }
                if !seen.insert(row.key.clone()) {
                    continue;
                }
                if seen.len() > 10000 {
                    return Err(LIMIT.into());
                }
                let raw = match self.route {
                    "mangaforfree" => row.title.contains("Raw"),
                    "manhwaclubnet" => row.title.ends_with(" raw"),
                    _ => {
                        chapters.push(row);
                        continue;
                    }
                };
                if s.language == "multi" || (s.language == "ko") == raw {
                    chapters.push(row);
                }
            }
            if self.mode != ChapterMode::MangaAjaxPaginated {
                break;
            }
            if page == 32 {
                return Err(LIMIT.into());
            }
        }
        preferences::chapters(s, &mut chapters);
        if chapters.is_empty() {
            return Err("source.unavailable".into());
        }
        if s.provider() == "gedecomix" {
            let names: BTreeSet<_> = chapters.iter().map(|c| c.title.clone()).collect();
            for row in &mut chapters {
                if names.contains(&format!("{} 2", row.title)) {
                    row.number = Some(1.0);
                }
            }
        }
        if s.provider() == "doujinshell" && chapters.len() == 1 {
            chapters[0].title = "Capítulo".into();
        }
        if !matches!(s.provider(), "acervohentai" | "manga24") {
            chapters.reverse();
        }
        Ok(chapters)
    }

    fn index(
        &self,
        s: &Site,
        key: &str,
        page: u32,
        series_id: Option<&str>,
    ) -> ResultOf<(Node, Option<String>)> {
        use ChapterMode::*;
        let base = s.base;
        let mut ajax = format!("{}/ajax/chapters/", key.trim_end_matches('/'));
        let mut form = Form::default();
        match self.mode {
            MangaPage => {
                let response = s.request(HostHttpRequest::get(key))?;
                return Ok((document(&response.body)?, dates::reference(&response)));
            }
            MangaAjax => {}
            MangaAjaxPaginated => ajax.push_str(&format!("?{}={page}", self.page_param)),
            MangaAjaxQuery => {
                ajax = format!("{base}/index.php");
                form.add(
                    "manga-core",
                    s.path(key)?.rsplit('/').next().ok_or(INVALID)?,
                );
                form.add("manga_ajax", "1");
                form.add("maction", "get_chapters");
            }
            AdminAjax | AdminAjaxGetChapters => {
                ajax = format!("{base}/wp-admin/admin-ajax.php");
                let id = series_id.ok_or(INVALID)?;
                if self.mode == AdminAjax {
                    form.add("action", "manga_get_chapters");
                    form.add("manga", id);
                } else {
                    form.add("action", "wp-manga-get-chapters");
                    form.add("manga_id", id);
                    form.add("offset", "0");
                }
            }
        }
        let response = s.request(post(&ajax, &form.body()))?;
        if self.mode == AdminAjaxGetChapters {
            let value: serde_json::Value =
                serde_json::from_str(&response.body).map_err(|_| INVALID)?;
            if value["success"].as_bool() == Some(false) {
                return Err(DENIED.into());
            }
            return Ok((
                document(value["data"]["html"].as_str().ok_or(INVALID)?)?,
                dates::reference(&response),
            ));
        }
        Ok((document(&response.body)?, dates::reference(&response)))
    }
}

impl Reader for Madara {
    fn madara_discovery(&self) -> Option<&Madara> {
        Some(self)
    }

    fn filters(&self, site: &Site) -> Vec<FilterDef> {
        catalog::filters(self, site)
    }

    fn browse(
        &self,
        site: &Site,
        listing: &str,
        page: u32,
        query: &str,
        f: &[FilterValue],
    ) -> ResultOf<BookPage> {
        catalog::browse(self, site, listing, page, query, f)
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        let endpoint = s.reader_url(key)?;
        let doc = s.get(&endpoint)?;
        let mut title = text(&doc, self.title)?.ok_or(INVALID)?;
        if matches!(self.route, "manhwadashraw" | "ero18x")
            && let Some((base, kind)) = title.rsplit_once(">>")
            && !base.trim().is_empty()
            && kind.split_whitespace().count() <= 1
        {
            title = base.trim().to_owned();
        }
        let title = if preferences::clean_titles(s, false) {
            preferences::strip_version(&title)
        } else {
            title
        };
        let mut people = values(&doc, self.author)?;
        for artist in values(&doc, self.artist)? {
            if !people.contains(&artist) {
                people.push(artist);
            }
        }
        let mut genres = values(&doc, self.genres)?;
        let mut status = if self.status.is_empty() {
            None
        } else {
            doc.select(self.status)?
                .pop()
                .map(|v| v.text().trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        if self.route == "noindexscan" {
            for row in doc.select(".mch-work__metadata div")? {
                match text(&row, "dt")?.as_deref() {
                    Some("Autor" | "Artista") => people.extend(values(&row, "a")?),
                    Some("Tipo") => genres.extend(values(&row, "dd")?),
                    Some("Gêneros" | "Tags") => genres.extend(values(&row, "a")?),
                    _ => {}
                }
            }
        }
        if self.route == "goodtoon" {
            status = text(&doc, self.status)?;
            if let Some(raw) = text(&doc, "div.manga-summary-genres")? {
                genres = raw
                    .split(',')
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
        }
        if self.route == "jellycomics" {
            for row in doc.select("li:has(strong)")? {
                let label = text(&row, "strong")?.unwrap_or_default();
                if label.contains("Thể loại") || label.contains("Thẻ") {
                    genres.extend(values(&row, "a")?);
                }
                let raw = row.text();
                let value = raw
                    .trim()
                    .trim_start_matches(&label)
                    .trim_start_matches(':')
                    .trim();
                if label.contains("Trạng thái") {
                    status = Some(value.into());
                }
                if label.contains("Tác giả") && !value.is_empty() {
                    people.push(value.into());
                }
            }
        }
        genres.extend(values(&doc, self.tags)?);
        metadata::finish(
            s,
            &doc,
            BookDetails {
                key: key.into(),
                title,
                author: None,
                status,
                genres,
                description: paragraph(&doc, self.summary)?,
                cover_url: cover(s, &doc, self.cover, key)?,
            },
            people,
        )
    }

    fn chapters(&self, s: &Site, key: &str) -> ResultOf<Vec<ChapterItem>> {
        self.collect(s, key, None)
    }

    fn illustrated_index(
        &self,
        s: &Site,
        key: &str,
        info: &mut EditionInfo,
    ) -> ResultOf<Vec<ChapterItem>> {
        self.collect(s, key, Some(info))
    }

    fn images(&self, s: &Site, key: &str) -> ResultOf<Vec<String>> {
        // Upstream requires a protected renderer, a session-bound exchange
        // or a verification step. Do not send those requests from the guest.
        if matches!(
            self.route,
            "littletyrant"
                | "mangarama"
                | "madaradex"
                | "mangasnosekai"
                | "ero18x"
                | "manhwadashraw"
                | "mangatilkisi"
                | "hentaicube"
                | "mangahubfr"
        ) {
            return Err(DENIED.into());
        }
        let requested = s.reader_url(key)?;
        let key = requested.as_str();
        let mut doc = s.get(key)?;
        if s.id.ends_with(".barmanga")
            && doc
                .select_first(".manga-reader-container + script")?
                .is_some()
        {
            return Err(DENIED.into());
        }
        // The list response can be a lock screen even when the first
        // response is a public pager. Its coin graphic is not a page.
        let check_access = |doc: &Node| -> ResultOf<()> {
            if self.route == "indimanga"
                && text(doc, ".reading-content")?.is_some_and(|v| {
                    v.split("Chapter")
                        .skip(1)
                        .any(|tail| tail.trim_start().starts_with("Locked"))
                })
            {
                return Err("source.subscription".into());
            }
            Ok(())
        };
        check_access(&doc)?;
        if doc.select_first("#single-pager")?.is_some() {
            doc = s.get(&format!("{key}?style=list"))?;
            check_access(&doc)?;
        }
        if doc
            .select_first(".reading-content div.displayImage + script")?
            .is_some()
        {
            return Err(UNSUPPORTED.into());
        }
        if self.route == "doodmanga" {
            if doc.select_first("div.text-center > script")?.is_some() {
                return Err(DENIED.into());
            }
            return images(&doc, key, self.pages, &["src"]);
        }
        if matches!(self.route, "manhuabug" | "manhuathai") {
            return images(
                &doc,
                key,
                self.pages,
                &["data-srcset", "data-src", "data-lazy-src", "src"],
            );
        }
        if self.route == "jellycomics" {
            return images(
                &doc,
                key,
                self.pages,
                &["data-bg", "data-src", "data-lazy-src", "src"],
            );
        }
        if self.route == "hentai4free" {
            return other::oneshot(&doc, key);
        }
        if self.route == "cartoonporn" {
            let mut urls = images(&doc, key, "img.manga-img", LAZY)?;
            let mut seen = BTreeSet::new();
            urls.retain(|url| url.contains("/WP-manga/data/") && seen.insert(url.clone()));
            if urls.is_empty() {
                return Err(INVALID.into());
            }
            return Ok(urls);
        }
        if self.route == "mangadistrict" {
            return images(
                &doc,
                key,
                self.pages,
                &["data-wpfc-original-src", "data-src", "data-lazy-src", "src"],
            );
        }
        if s.uses_page_containers() {
            return page_images(s, &doc, key);
        }
        let nodes = doc.select(self.pages)?;
        if nodes.is_empty() {
            if s.provider() == "doujinshell"
                && doc.select_first(".reading-content iframe")?.is_some()
            {
                return Err(UNSUPPORTED.into());
            }
            return Err(INVALID.into());
        }
        if nodes.len() > 1024 {
            return Err(LIMIT.into());
        }
        let attrs: &[&str] = match s.provider() {
            "mangagg" => &[
                "data-src",
                "data-lazy-src",
                "data-cfsrc",
                "data-manga-src",
                "src",
            ],
            "zazamanga" => &["data-src", "data-lazy-src", "srcset", "data-cfsrc", "src"],
            _ => LAZY,
        };
        let mut urls = nodes
            .iter()
            .map(|node| routes::artwork(s, node, key, attrs))
            .collect::<ResultOf<Vec<_>>>()?;
        if s.provider() == "yonabar" {
            routes::yonabar(&doc, &mut urls)?;
        }
        Ok(urls)
    }
}
