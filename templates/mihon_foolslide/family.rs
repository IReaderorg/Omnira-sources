// SPDX-License-Identifier: Apache-2.0
// Keiyoushi FoolSlide.kt. Never post age confirmation or alter session cookies.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("../mihon_mangathemesia/dated_html.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/attr.rs");

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    if matches!(
        SLUG,
        "seinagi" | "seinagies" | "seinagiadulto" | "noranofansub"
    ) {
        Some(from_link)
    } else {
        None
    }
}

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

// The grants on a reader also cover its other pages. A reader operation must
// still belong to this installation's exact path and the selected series.
fn route(url: &str) -> Reply<&str> {
    let raw = path(url)?;
    let lower = raw.to_ascii_lowercase();
    if ["%2f", "%5c", "%25", "%3f", "%23"]
        .iter()
        .any(|s| lower.contains(s))
    {
        return Err(DENIED.into());
    }
    if MODIFIER.is_empty() {
        Ok(raw)
    } else {
        raw.strip_prefix(MODIFIER.trim_start_matches('/'))
            .and_then(|p| p.strip_prefix('/'))
            .ok_or_else(|| DENIED.into())
    }
}

fn series_slug(url: &str) -> Reply<&str> {
    let slug = route(url)?
        .strip_prefix("series/")
        .ok_or(DENIED)?
        .trim_end_matches('/');
    if slug.is_empty() || slug.contains('/') {
        return Err(DENIED.into());
    }
    Ok(slug)
}

fn chapter_route(url: &str) -> Reply<(&str, &str)> {
    route(url)?
        .strip_prefix("read/")
        .and_then(|s| s.split_once('/'))
        .filter(|(slug, tail)| !slug.is_empty() && !tail.is_empty())
        .ok_or_else(|| DENIED.into())
}

fn chapter_link(series: &str, href: &str) -> Reply<String> {
    let key = link(series, href)?;
    if chapter_route(&key)?.0 != series_slug(series)? {
        return Err(DENIED.into());
    }
    Ok(key)
}

fn public(doc: &Node) -> Reply<()> {
    if doc.select_first("form input[name='adult']")?.is_some() {
        return Err(DENIED.into());
    }
    Ok(())
}

// The first page is an anonymous search form. A later page is reachable
// only through a public anchor from this query, never by guessing an offset.
fn search(q: &str, n: u32) -> Reply<Option<(String, Node, bool)>> {
    if n > 4 {
        return Err(LIMIT.into());
    }
    let mut url = format!("{BASE}{MODIFIER}/search/");
    let mut req = HostHttpRequest::post(&url, format!("search={}", encode(q)));
    req.headers.insert(
        "content-type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    let mut visited = std::collections::BTreeSet::new();
    for number in 1..=n {
        if !visited.insert(url.clone()) {
            return Err(INVALID.into());
        }
        req.allow_redirects = false;
        req.use_cookies = false;
        let reply = http::request(&req)?;
        if reply.final_url != url {
            return Err(DENIED.into());
        }
        let doc = Node::parse(&response(reply)?)?;
        public(&doc)?;
        let next = doc
            .select_first("a[href]:has(span.next)")?
            .and_then(|node| node.attr("href"))
            .filter(|s| !s.trim().is_empty() && !s.starts_with('#'));
        if number == n {
            return Ok(Some((url, doc, next.is_some())));
        }
        let Some(href) = next else { return Ok(None) };
        url = link(&url, &href)?;
        if !route(&url)?.starts_with("search/") {
            return Err(DENIED.into());
        }
        req = HostHttpRequest::get(&url);
    }
    Err(LIMIT.into())
}

fn directory(listing: &str, q: &str, n: u32) -> Reply<(Vec<(BookItem, i64)>, bool)> {
    let (url, doc, more, reference) = if listing == "search" {
        let Some((url, doc, more)) = search(q, n)? else {
            return Ok((vec![], false));
        };
        (url, doc, more, None)
    } else {
        let section = if listing == "latest" {
            "latest"
        } else {
            "directory"
        };
        let url = format!("{BASE}{MODIFIER}/{section}/{n}/");
        let (doc, reference) = dated_document(&url)?;
        public(&doc)?;
        let more = doc.select_first("div.next")?.is_some();
        (url, doc, more, reference)
    };
    let selector = if SLUG == "juinjutsuteamreader" && listing != "latest" {
        "div.series_element"
    } else {
        "div.group"
    };
    let mut rows = vec![];
    for row in doc.select(selector)? {
        let a = first(&row, "a[title]")?;
        let image = row
            .select_first("img")?
            .and_then(|n| n.attr("src"))
            .map(|v| v.replace("/thumb_", "/"));
        let date = if SLUG == "noranofansub" {
            label(&row, "div.element div.meta_r")?
                .and_then(|s| upload_date(s.split_once(", ")?.1, reference.as_deref(), false))
                .unwrap_or(0)
        } else {
            0
        };
        rows.push((
            BookItem {
                title: a.text(),
                author: None,
                key: link(&url, &a.attr("href").ok_or(INVALID)?)?,
                cover_url: cover(&url, image),
            },
            date,
        ));
    }
    Ok((rows, more))
}

pub fn browse(listing: &str, q: &str, n: u32, _: &[FilterValue]) -> Reply<BookPage> {
    if n > 1 && listing == "latest" && SLUG == "noranofansub" {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let (rows, has_next_page) = if SLUG == "noranofansub" && listing == "latest" {
        let mut entries = vec![];
        for i in 1..=8 {
            let (batch, more) = directory("popular", "", i)?;
            entries.extend(batch);
            if !more {
                break;
            }
            if i == 8 {
                return Err(LIMIT.into());
            }
        }
        entries.sort_by_key(|(_, date)| std::cmp::Reverse(*date));
        (entries, false)
    } else {
        directory(listing, q, n)?
    };
    Ok(BookPage {
        books: rows.into_iter().map(|(book, _)| book).collect(),
        has_next_page,
    })
}

fn fact(info: &Node, keys: &[&str]) -> Reply<Option<String>> {
    for b in info.select("b")? {
        if !keys.iter().any(|s| b.text().to_lowercase().contains(s)) {
            continue;
        }
        let html = info.outer_html();
        if let Some((_, s)) = html.split_once(&b.outer_html()) {
            let value = s
                .split('<')
                .next()
                .unwrap_or_default()
                .trim()
                .trim_start_matches(':')
                .trim();
            if !value.is_empty() {
                return Ok(Some(utilities::entities(value)?));
            }
        }
    }
    Ok(None)
}

// Juin Jutsu puts the field label in a child element, with the value and
// a separate line of search terms in the surrounding div's own text.
fn italian_field(info: &Node, selector: &str) -> Reply<Option<String>> {
    let Some(node) = info.select_first(selector)? else {
        return Ok(None);
    };
    let html = node.outer_html();
    let mut inner = html
        .split_once('>')
        .and_then(|(_, body)| body.rsplit_once("</"))
        .ok_or(INVALID)?
        .0;
    let mut plain = String::new();
    // Element-scoped `:scope` is not supported by the host selector engine.
    // FoolSlide's Italian fields use only a bold label and line breaks, so
    // remove those supported nodes while preserving their surrounding text.
    for child in node.select("b, br")? {
        let markup = child.outer_html();
        let (before, after) = inner.split_once(&markup).ok_or(INVALID)?;
        plain.push_str(before);
        if markup.starts_with("<br") {
            plain.push('\n');
        }
        inner = after;
    }
    plain.push_str(inner);
    if plain.contains('<') {
        return Ok(None);
    }
    let decoded = utilities::entities(&plain)?;
    let field = decoded
        .trim()
        .trim_start_matches(':')
        .trim()
        .lines()
        .filter(|line| {
            !(selector == "div.trama" && line.starts_with("Capitoli ") && line.contains(" ITA, "))
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok((!field.trim().is_empty()).then(|| field.trim().to_owned()))
}

pub fn details(key: &str) -> Reply<BookDetails> {
    series_slug(key)?;
    let doc = document(key)?;
    public(&doc)?;
    let custom = SLUG == "juinjutsuteamreader";
    let info = doc.select_first(if custom { "div.info_comic" } else { "div.info" })?;
    let image = doc
        .select_first(if custom {
            "div.thumbnail_comic img"
        } else {
            "div.thumbnail img, table.thumb img"
        })?
        .and_then(|n| n.attr("src"))
        .map(|s| s.replace("/thumb_", "/"));
    let title =
        label(&doc, if custom { "div.title_high" } else { "h1.title" })?.unwrap_or_else(|| {
            key.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("")
                .replace('_', " ")
        });
    let (author, description) = match info {
        Some(info) if custom => (
            italian_field(&info, "div.autore")?,
            italian_field(&info, "div.trama")?,
        ),
        Some(info) => {
            let writer = fact(&info, &["author", "autore"])?;
            let artist = fact(&info, &["artist"])?;
            let credit = match (writer, artist) {
                (Some(a), Some(b)) if a != b => Some(format!("{a}, {b}")),
                (a, b) => a.or(b),
            };
            let mut summary = fact(&info, &["synopsis", "description", "trama"])?;
            if summary.is_none() && matches!(SLUG, "seinagi" | "seinagies" | "seinagiadulto") {
                summary = fact(&info, &["descripción"])?;
            }
            (credit, summary)
        }
        None => (None, None),
    };
    let mut cover_url = cover(key, image);
    if cover_url.is_none() && !custom {
        let rows = doc.select("div.group div.element, div.list div.element")?;
        if let Some(last) = rows.last()
            && let Some(href) = last.select_first("a[title]")?.and_then(|a| a.attr("href"))
            && let Ok(chapter_url) = chapter_link(key, &href)
        {
            // A missing cover cannot authorize a different host or age confirmation.
            match pages(&chapter_url) {
                Ok(images) => cover_url = images.into_iter().next().filter(|s| local(s).is_ok()),
                Err(code) if code == INVALID || code == "source.removed" => (),
                Err(code) => return Err(code),
            }
        }
    }
    Ok(BookDetails {
        key: key.into(),
        title,
        cover_url,
        genres: vec![],
        status: None,
        author,
        description,
    })
}

fn italian_numbers(tail: &str) -> Reply<(Option<u32>, f32)> {
    let mut fields = tail.trim_end_matches('/').split('/');
    if fields.next() != Some("it") {
        return Err(INVALID.into());
    }
    let digits = |s: &&str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let volume = fields
        .next()
        .filter(digits)
        .ok_or(INVALID)?
        .parse::<u32>()
        .map_err(|_| INVALID)?;
    let chapter = fields.next().filter(digits).ok_or(INVALID)?;
    let part = fields.next().filter(digits).unwrap_or("0");
    let n = format!("{chapter}.{part}")
        .parse::<f32>()
        .map_err(|_| INVALID)?;
    if !n.is_finite() {
        return Err(INVALID.into());
    }
    Ok(((volume != 0).then_some(volume), n))
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    series_slug(key)?;
    let custom = SLUG == "juinjutsuteamreader";
    let selector = if custom {
        "div.group_comic div.element"
    } else {
        "div.group div.element, div.list div.element"
    };
    let mut out = vec![];
    let (doc, reference) = dated_document(key)?;
    public(&doc)?;
    let names = series_names(
        label(&doc, if custom { "div.title_high" } else { "h1.title" })?,
        None,
    );
    for row in doc.select(selector)?.into_iter().rev() {
        let a = first(&row, "a[title]")?;
        if custom && a.text().trim().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let mut c = chapter(
            chapter_link(key, &a.attr("href").ok_or(INVALID)?)?,
            a.text(),
        )?;
        c.series = names.clone();
        c.date_upload = label(&row, "div.meta_r")?.and_then(|s| {
            upload_date(&s, reference.as_deref(), false)
                .or_else(|| upload_date(s.split_once(", ")?.1, reference.as_deref(), false))
        });
        if custom {
            let (volume, number) = italian_numbers(chapter_route(&c.key)?.1)?;
            c.volume = volume;
            c.number = Some(number);
        }
        out.push(c);
    }
    Ok(out)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    chapter_route(key)?;
    let doc = document(key)?;
    public(&doc)?;
    let script = doc
        .select("script:not([src])")?
        .into_iter()
        .map(|node| node.outer_html())
        .find(|s| s.contains("var pages = "))
        .ok_or(INVALID)?;
    let (_, json) = script.split_once("var pages = ").ok_or(INVALID)?;
    let list = serde_json::Deserializer::from_str(json)
        .into_iter::<Vec<serde_json::Value>>()
        .next()
        .ok_or(INVALID)?
        .map_err(|_| INVALID)?;
    if list.len() > 512 {
        return Err(LIMIT.into());
    }
    list.iter()
        .map(|v| absolute(key, v["url"].as_str().ok_or(INVALID)?))
        .collect()
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let mut pieces = route(url)?.split('/');
    if !matches!(pieces.next(), Some("series" | "read")) {
        return Err(DENIED.into());
    }
    let slug = pieces.next().filter(|s| !s.is_empty()).ok_or(DENIED)?;
    details(&format!("{BASE}{MODIFIER}/series/{slug}/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_the_series_and_reader_root_before_opening_a_chapter() {
        let work = format!("{BASE}{MODIFIER}/series/sample/");
        let episode = format!("{BASE}{MODIFIER}/read/sample/en/1/2/");
        assert_eq!(
            chapter_link(&work, &episode).as_deref(),
            Ok(episode.as_str())
        );
        for bad in [
            format!("{BASE}{MODIFIER}/read/other/en/1/2/"),
            format!("{BASE}{MODIFIER}/read/sample%2Fother/en/1/2/"),
            format!("{BASE}{MODIFIER}read/sample/en/1/2/"),
            format!("{BASE}{MODIFIER}/account/sample/"),
        ] {
            assert!(chapter_link(&work, &bad).is_err());
        }
    }

    #[test]
    fn italian_reader_keeps_split_chapters_in_their_original_volume() {
        assert_eq!(italian_numbers("it/2/4/5/").ok(), Some((Some(2), 4.5)));
        assert_eq!(italian_numbers("it/0/4/").ok(), Some((None, 4.0)));
        assert!(italian_numbers("en/2/4/5/").is_err());
        assert!(italian_numbers("it/2/index/").is_err());
    }
}
