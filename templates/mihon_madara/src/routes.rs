//! URL rules from Keiyoushi's Madara extensions, Apache-2.0.
use super::*;

impl Site {
    pub(crate) fn indonesian_zmanga(&self) -> bool {
        matches!(
            self.id,
            "org.omnira.id.crotpedia"
                | "org.omnira.id.maidmanga"
                | "org.omnira.id.mangapoi"
                | "org.omnira.id.shirodoujin"
        )
    }

    // These indexes use a single chapter slug under the current work.
    pub(crate) fn uses_chapter_slugs(&self) -> bool {
        matches!(
            self.id,
            "org.omnira.es.doujinshell"
                | "org.omnira.id.klikmanga"
                | "org.omnira.id.otascans"
                | "org.omnira.es.manhwalatino"
                | "org.omnira.es.richtoscan"
                | "org.omnira.es.taurusfansub"
                | "org.omnira.es.topcomicporno"
                | "org.omnira.es.topcomicpornonet"
                | "org.omnira.pt.acervohentai"
                | "org.omnira.pt.littletyrant"
                | "org.omnira.pt.mangalivreto"
                | "org.omnira.pt.minitwoscan"
        )
    }

    // MadaraBase.archiveManga and parseSearchCards use the path of the
    // series link. Only normalize cards on readers with matching fixtures.
    pub(crate) fn uses_archive_paths(&self) -> bool {
        self.uses_chapter_slugs()
            || matches!(
                self.id,
                "org.omnira.es.inventariooculto"
                    | "org.omnira.es.kazokuden"
                    | "org.omnira.es.toones"
                    | "org.omnira.pt.amuy"
                    | "org.omnira.pt.covenscan"
                    | "org.omnira.pt.hentaiteca"
                    | "org.omnira.pt.mrtenzus"
                    | "org.omnira.pt.nebulosascan"
                    | "org.omnira.pt.ninjascan"
                    | "org.omnira.pt.nocturnesummer"
                    | "org.omnira.pt.pinkseaunicorn"
                    | "org.omnira.pt.tankouhentai"
                    | "org.omnira.pt.tiamanhwa"
                    | "org.omnira.pt.yaoifanclub"
                    | "org.omnira.pt.yuriverso"
            )
    }

    // MadaraBase.parsePages maps page containers, not every image in them.
    // Limit this change to the public static readers checked against that layout.
    pub(crate) fn uses_page_containers(&self) -> bool {
        (self.uses_archive_paths()
            && !matches!(
                self.id,
                "org.omnira.es.manhwalatino"
                    | "org.omnira.es.topcomicporno"
                    | "org.omnira.es.topcomicpornonet"
                    | "org.omnira.pt.littletyrant"
                    | "org.omnira.es.doujinshell"
            ))
            || matches!(
                self.id,
                "org.omnira.es.hadesnofansub"
                    | "org.omnira.es.houseofotakus"
                    | "org.omnira.es.marmota"
                    | "org.omnira.es.monopolyscan"
                    | "org.omnira.es.mundomanhwa"
                    | "org.omnira.es.ragnarokscanlation"
                    | "org.omnira.es.vermanhwas"
                    | "org.omnira.es.yurionline"
                    | "org.omnira.pt.arthurscan"
                    | "org.omnira.pt.cafecomyaoi"
                    | "org.omnira.pt.euphoriascan"
                    | "org.omnira.pt.fleurblanche"
                    | "org.omnira.pt.flowermanga"
                    | "org.omnira.pt.kamisamaexplorer"
            )
    }

    pub(crate) fn review_covers(&self) -> bool {
        self.indonesian_zmanga()
            || self.uses_chapter_slugs()
            || self.uses_page_containers()
            || matches!(
                self.id,
                "org.omnira.pt.blackoutcomics"
                    | "org.omnira.es.akaya"
                    | "org.omnira.es.lectortmounoriginal"
                    | "org.omnira.es.apollcomics"
                    | "org.omnira.es.begatranslation"
                    | "org.omnira.es.capibaracomic"
                    | "org.omnira.es.manhwaonline"
                    | "org.omnira.es.dragontranslationorg"
                    | "org.omnira.es.inmortalscan"
                    | "org.omnira.es.mangasnosekai"
                    | "org.omnira.pt.blackparadise"
                    | "org.omnira.pt.hentaitecanet"
                    | "org.omnira.pt.inkapk"
                    | "org.omnira.pt.noindexscan"
            )
    }

    pub fn catalog_cover(&self, url: String) -> Option<String> {
        if !self.review_covers() {
            return (origin(&url).ok()? == self.origin).then_some(url);
        }
        // The contract is fixed per instance. The host checks grants on every reply.
        static SUPPORTED: std::sync::LazyLock<bool> =
            std::sync::LazyLock::new(|| COVER_ORIGINS.supported());
        public_cover(self.origin, url, *SUPPORTED)
    }

    pub(crate) fn provider(&self) -> &str {
        self.id.rsplit('.').next().unwrap_or("")
    }

    pub(crate) fn single_series(&self) -> bool {
        matches!(
            self.provider(),
            "frierenonline" | "battleinfivesecondsaftermeeting"
        )
    }

    // Keep saved keys unchanged when an upstream reader moves. Only the
    // request is remapped, and only after checking the original origin.
    pub(crate) fn reader_url(&self, key: &str) -> ResultOf<String> {
        let path = self.path(key)?;
        if self.provider() == "bakamh" {
            if path.starts_with("manga/") {
                return Err("source.removed".into());
            }
            if path.starts_with("manhwa/") && path.split('/').count() == 2 {
                return self.url(&path.to_lowercase(), key.ends_with('/'));
            }
        }
        if self.provider() == "allporncomicsco"
            && let Some(rest) = path.strip_prefix("comic/")
        {
            return self.url(&format!("manga/{rest}"), key.ends_with('/'));
        }
        Ok(key.into())
    }

    pub(crate) fn series_link(&self, page: &str, href: &str) -> ResultOf<String> {
        let mut link = absolute(page, href)?;
        if self.provider() == "fastestmanga" {
            let bare = self.origin.strip_prefix("https://www.").ok_or(DENIED)?;
            if let Some(path) = link.strip_prefix(&format!("https://{bare}/")) {
                link = format!("{}/{path}", self.origin);
            }
            if let Some(path) = link
                .strip_prefix(self.origin)
                .filter(|p| p.starts_with("/manga/"))
            {
                link = format!("{}{path}", self.base);
            }
            // Do not use the other language's card, even on the same host.
            if !link.starts_with(&format!("{}/manga/", self.base)) {
                return Err(DENIED.into());
            }
        }
        self.reader_url(&link)
    }
}

pub(super) fn public_cover(site: &str, mut url: String, negotiated: bool) -> Option<String> {
    let host = origin(&url).ok()?;
    if host != site && !negotiated {
        return None;
    }
    // Only a numeric cache hint can be removed without persisting a signed query.
    if let Some((path, query)) = url.split_once('?') {
        let revision = query.strip_prefix("v=").unwrap_or(query);
        if revision.is_empty()
            || revision.len() > 20
            || !revision.bytes().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        url.truncate(path.len());
    }
    Some(url)
}

fn original_size(url: &str, letters_only: bool) -> Option<String> {
    let (stem, extension) = url.rsplit_once('.')?;
    if extension.is_empty()
        || !extension.bytes().all(|b| {
            b.is_ascii_alphabetic() || (!letters_only && (b.is_ascii_digit() || b == b'_'))
        })
    {
        return None;
    }
    let (base, dimensions) = stem.rsplit_once('-')?;
    let (width, height) = dimensions.split_once('x')?;
    if [width, height]
        .iter()
        .any(|v| v.is_empty() || !v.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    Some(format!("{base}.{extension}"))
}

pub(crate) fn thumbnail(site: &Site, url: String, archive: bool) -> Option<String> {
    let provider = site.provider();
    let mut thumb = url;
    if matches!(provider, "fastestmanga" | "rankermanga")
        && let Some((proxy, path)) = thumb
            .strip_prefix("https://")
            .and_then(|s| s.split_once('/'))
        && proxy
            .strip_prefix('i')
            .and_then(|s| s.strip_suffix(".wp.com"))
            .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
    {
        thumb = format!("https://{}", path.split('?').next()?);
    }
    thumb = site.catalog_cover(thumb)?;
    if provider == "rankermanga" && thumb.ends_with("/no-image.jpg") {
        return None;
    }
    if provider == "begatranslation" {
        let suffix = if archive { "-193x278" } else { "-175x238" };
        return Some(thumb.replacen(suffix, "", 1));
    }
    if matches!(
        provider,
        "nhentaiyaoi"
            | "mangahot"
            | "rubycomics"
            | "webtoonxyz"
            | "manga24"
            | "blackparadise"
            | "nanomanga"
            | "averisfansub"
            | "merlinmanga"
            | "nonafansub"
            | "sacguzellik"
            | "turkcemanga"
            | "hentaicube"
    ) || (provider == "capibaracomic" && !archive)
        || site.id == "org.omnira.es.manhwaonline"
    {
        return Some(original_size(&thumb, provider == "webtoonxyz").unwrap_or(thumb));
    }
    Some(thumb)
}

pub(crate) fn artwork(site: &Site, node: &Node, base: &str, attrs: &[&str]) -> ResultOf<String> {
    let extra = match site.provider() {
        "mangascantrad" => Some("data-mst-reader-src"),
        "capibaracomic" => Some("data-srcset"),
        "jellycomics" => Some("data-bg"),
        "mangadistrict" => Some("data-wpfc-original-src"),
        "anyonemanga" => Some("data-encrypted-src"),
        "nonafansub"
            if node
                .attr("class")
                .is_some_and(|v| v.split_whitespace().any(|c| c == "madarwv-img")) =>
        {
            return Err(DENIED.into());
        }
        "portalyaoi" if node.attr("data-obf").is_some() => return Err(UNSUPPORTED.into()),
        _ => None,
    };
    if let Some(name) = extra
        && node.attr(name).is_some_and(|v| !v.trim().is_empty())
    {
        // Only accept a readable URL. Never decode protected attributes.
        if name == "data-encrypted-src"
            && !node
                .attr(name)
                .is_some_and(|v| v.starts_with("https://") || v.starts_with('/'))
        {
            return Err(DENIED.into());
        }
        return image(node, base, &[name]);
    }
    if site.provider() == "nhentaiyaoi" {
        for &name in attrs {
            if let Some(v) = node.attr(name).filter(|v| !v.trim().is_empty()) {
                if let Some(path) = v.trim().strip_prefix("http://")
                    && name != "srcset"
                {
                    return absolute(base, &format!("https://{path}"));
                }
                break;
            }
        }
    }
    image(node, base, attrs)
}

// The YonaBar reader substitutes literal image hostnames. Extract only a
// static pair and leave authorization of the resulting host to review_origin.
pub(crate) fn yonabar(doc: &Node, urls: &mut [String]) -> ResultOf<()> {
    let mut hosts = std::collections::BTreeMap::new();
    for script in doc.select("script")? {
        let body = script.text();
        if !body.contains(".wp-manga-chapter-img") {
            continue;
        }
        for clause in body.split("src.replace(\"").skip(1) {
            let Some((from, tail)) = clause.split_once("\",") else {
                continue;
            };
            let Some((to, _)) = tail
                .trim_start()
                .strip_prefix('"')
                .and_then(|v| v.split_once("\")"))
            else {
                continue;
            };
            if [from, to].iter().any(|s| {
                s.len() > 253
                    || !s.contains('.')
                    || !s
                        .bytes()
                        .all(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'.'))
            }) {
                return Err(DENIED.into());
            }
            if hosts.len() >= 32 {
                return Err(LIMIT.into());
            }
            hosts.insert(from.to_owned(), to.to_owned());
        }
    }
    for url in urls {
        let host = origin(url)?;
        if let Some(new) = hosts.get(&host[8..]) {
            *url = format!("https://{new}{}", &url[host.len()..]);
        }
    }
    Ok(())
}

/// These providers explicitly accept a chapter or taxonomy link in search.
/// Resolve only registered host and directory combinations.
pub(crate) fn linked_search(s: &Site) -> bool {
    matches!(
        s.provider(),
        "fastestmanga"
            | "nhentaiyaoi"
            | "merlinmanga"
            | "allporncomicsco"
            | "goodtoon"
            | "kensscan"
            | "zazamanga"
            | "noindexscan"
            | "hentaitecanet"
            | "averisfansub"
    ) || s.id == "org.omnira.es.manhwaonline"
}

pub(crate) fn series_links(c: &Madara, s: &Site) -> bool {
    linked_search(s)
        || (!s.single_series()
            && slug(c.directory).is_ok()
            && !c.title.is_empty()
            && !matches!(
                c.route,
                "manhwadashraw"
                    | "ero18x"
                    | "mangasnosekai"
                    | "mangarama"
                    | "littletyrant"
                    | "madaradex"
                    | "mangatilkisi"
                    | "hentaicube"
                    | "mangahubfr"
            ))
}

pub(crate) fn linked(c: &Madara, s: &Site, query: &str, page: u32) -> ResultOf<Option<BookPage>> {
    let name = s.provider();
    if !query.starts_with("https://") {
        return Ok(None);
    }
    if !series_links(c, s) {
        return Err(UNSUPPORTED.into());
    }
    let url = query.split(['?', '#']).next().ok_or(INVALID)?;
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|v| v.split_once('/'))
        .ok_or(INVALID)?;
    let primary = s.origin.strip_prefix("https://").ok_or(DENIED)?;
    let alias = matches!(name, "fastestmanga" | "nhentaiyaoi" | "averisfansub")
        && primary.strip_prefix("www.").unwrap_or(primary)
            == host.strip_prefix("www.").unwrap_or(host);
    if host != primary && !alias {
        return Err(DENIED.into());
    }
    let link = s.reader_url(&format!("{}/{path}", s.origin))?;
    let relative = path_key(s.base, &link)?;
    let mut segments = relative.split('/');
    let folder = segments.next().ok_or(INVALID)?;
    let series = segments.next().ok_or(INVALID)?;
    let mut url = format!("{}/{folder}/{series}/", s.base);
    if name == "hentaitecanet" && series == "page" {
        return Err(INVALID.into());
    }
    if (name == "noindexscan" && folder == "manga")
        || (name != "noindexscan" && folder == c.directory)
    {
        let mut books = vec![];
        if page == 1 {
            // Only import a chapter when the public parent index contains it.
            // Do not follow numeric post redirects or guess a different series.
            if !linked_search(s) && segments.next().is_some() {
                if segments.next().is_some() {
                    return Err(DENIED.into());
                }
                let wanted = s.path(&link)?;
                let rows = c.chapters(s, &url)?;
                if !rows.iter().any(|row| s.path(&row.key).ok() == Some(wanted)) {
                    return Err(DENIED.into());
                }
            }
            let book = c.details(s, &url)?;
            books.push(BookItem {
                key: book.key,
                title: book.title,
                author: book.author,
                cover_url: book.cover_url,
            });
        }
        return Ok(Some(BookPage {
            books,
            has_next_page: false,
        }));
    }
    if !(matches!(name, "fastestmanga" | "nhentaiyaoi" | "averisfansub")
        && matches!(folder, "manga-tag" | "manga-genre")
        || matches!(name, "nhentaiyaoi" | "averisfansub")
            && matches!(folder, "manga-author" | "manga-artist")
        || name == "averisfansub" && folder == "manga-release")
    {
        return Err(DENIED.into());
    }
    if page > 1 {
        url.push_str(&format!("page/{page}/"));
    }
    let doc = s.get(&url)?;
    let books = cards(s, &doc, &url, c.rows, c.link, "img")?;
    Ok(Some(BookPage {
        books,
        has_next_page: doc.select_first(c.next)?.is_some(),
    }))
}
