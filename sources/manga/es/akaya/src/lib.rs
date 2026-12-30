//! Apache-2.0. Keiyoushi extensions-source@79b9d048914d src/es/akaya.
//! Anonymous public Livewire requests. No persistent session or script execution.
use mihon_madara::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const MEDIA: &str = "https://api.akayamedia.com";
struct Akaya;

impl Profile for Akaya {
    const VERSION: u32 = 1;
    type Family = Self;
    const SITE: Site = Site {
        id: "org.omnira.es.akaya",
        name: "AKAYA",
        language: "es",
        origin: "https://akaya.io",
        base: "https://akaya.io",
        latest: true,
        nsfw: true,
    };
    fn reader() -> Self {
        Self
    }
}

fn series(s: &Site, url: &str) -> ResultOf<()> {
    let key = s.path(url)?.strip_prefix("serie/").ok_or(DENIED)?;
    slug(key).map_err(|_| DENIED)?;
    Ok(())
}
fn chapter(s: &Site, url: &str) -> ResultOf<()> {
    let path = s.path(url)?;
    if !matches!(
        path.split('/').collect::<Vec<_>>().as_slice(),
        ["chapter", _, ..] | ["serie", _, "chapter", _, ..]
    ) {
        return Err(DENIED.into());
    }
    Ok(())
}

fn livewire(
    s: &Site,
    token: &str,
    snapshot: &str,
    updates: Value,
    calls: Value,
) -> ResultOf<Value> {
    if token.is_empty() || token.len() > 512 || snapshot.is_empty() || snapshot.len() > 131072 {
        return Err(INVALID.into());
    }
    let payload = json!({"_token":token,"components":[{"snapshot":snapshot,"updates":updates,"calls":calls}]});
    let mut req = HostHttpRequest::post(
        format!("{}/livewire-c4e82cae/update", s.base),
        payload.to_string(),
    );
    for (k, v) in [
        ("Content-Type", "application/json"),
        ("Accept", "application/json"),
        ("X-Livewire", "1"),
    ] {
        req.headers.insert(k.into(), v.into());
    }
    let r = s.request(req)?;
    let mut reply: Value = serde_json::from_str(&r.body).map_err(|_| INVALID)?;
    let component = reply
        .get_mut("components")
        .and_then(|v| v.get_mut(0))
        .ok_or(INVALID)?
        .take();
    if !component.is_object() {
        return Err(INVALID.into());
    }
    Ok(component)
}
fn csrf(doc: &Node) -> ResultOf<String> {
    attr(doc, "meta[name='csrf-token']", "content")?.ok_or_else(|| INVALID.into())
}
fn next(doc: &Node) -> ResultOf<bool> {
    Ok(doc
        .select("nav[aria-label='Pagination Navigation'] button")?
        .iter()
        .any(|b| b.attr("wire:click").is_some_and(|a| a.contains("nextPage"))))
}
fn results(s: &Site, doc: &Node) -> ResultOf<BookPage> {
    let mut books = vec![];
    let mut seen = BTreeSet::new();
    for (selector, anchor) in [("div[role=link]", false), ("a[href*='/serie/']", true)] {
        for card in doc.select(selector)? {
            let href = if anchor {
                card.attr("href")
            } else {
                attr(&card, "a[href*='/serie/']", "href")?
            };
            let Some(link) = href else { continue };
            let url = absolute(&format!("{}/", s.base), &link)?;
            series(s, &url)?;
            let key = s.url(s.path(&url)?, false)?;
            let Some(title) = [
                text(&card, "div[data-flux-text]")?,
                text(&card, "h1, h2, h3, h4")?,
                attr(&card, "img", "alt")?,
            ]
            .into_iter()
            .flatten()
            .map(|t| t.trim().to_owned())
            .find(|t| !t.is_empty() && !t.eq_ignore_ascii_case("Card Image")) else {
                continue;
            };
            if !seen.insert(key.clone()) {
                continue;
            }
            let cover_url = attr(&card, "img", "src")?
                .and_then(|v| absolute(&format!("{}/", s.base), &v).ok())
                .and_then(|v| s.catalog_cover(v));
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url,
            });
        }
    }
    Ok(BookPage {
        books,
        has_next_page: next(doc)?,
    })
}
fn collect(
    s: &Site,
    doc: &Node,
    seen: &mut BTreeSet<String>,
    rows: &mut Vec<ChapterItem>,
) -> ResultOf<usize> {
    let start = rows.len();
    for link in doc.select("#chapters-container a[href*='/chapter/']")? {
        let raw = link.attr("href").ok_or(INVALID)?;
        if raw.ends_with("#lock")
            || link.attr("class").is_some_and(|v| {
                v.split_whitespace()
                    .any(|v| matches!(v, "locked" | "premium"))
            })
            || link.select_first(".fa-lock")?.is_some()
        {
            continue;
        }
        let key = absolute(&format!("{}/", s.base), &raw)?;
        chapter(s, &key)?;
        if seen.insert(key.clone()) {
            rows.push(ChapterItem {
                key,
                title: String::new(),
                number: None,
                date_upload: None,
            });
        }
    }
    Ok(rows.len() - start)
}

// Read only the JSON value following the public assignment. Never execute the page script.
fn chapter_data(html: &str) -> ResultOf<Vec<String>> {
    let raw = html
        .split_once("var chapterData =")
        .ok_or(INVALID)?
        .1
        .trim_start();
    let data = serde_json::Deserializer::from_str(raw)
        .into_iter::<Value>()
        .next()
        .ok_or(INVALID)?
        .map_err(|_| INVALID)?;
    let images = data["images"].as_array().ok_or(INVALID)?;
    if images.is_empty() || images.len() > 1024 {
        return Err(INVALID.into());
    }
    let mut ordered = Vec::with_capacity(images.len());
    for image in images {
        let name = image["image"].as_str().ok_or(INVALID)?;
        let url = format!("{MEDIA}/chapters/{name}");
        path_key(MEDIA, &url)?;
        ordered.push((image["order_sort"].as_i64().unwrap_or_default(), url));
    }
    ordered.sort_by_key(|entry| entry.0);
    Ok(ordered.into_iter().map(|(_, url)| url).collect())
}

// Filters.kt uses numeric genre IDs. Only IDs from this registration can
// become Livewire calls. A free-text search takes precedence, as upstream.
const GENRES: &[(&str, u32)] = &[
    ("Acción", 9),
    ("Arte", 34),
    ("Amor entre chicos", 18),
    ("Comedia", 21),
    ("Crimen", 25),
    ("Distopía", 15),
    ("Drama", 35),
    ("Fantasía", 8),
    ("Amor entre chicas", 27),
    ("Isekai", 19),
    ("LGBTQ+", 16),
    ("Monstruos", 10),
    ("Contenido adulto", 17),
    ("Psicológico", 26),
    ("Romance", 24),
    ("Ciencia ficción", 23),
    ("Recuentos de la vida", 13),
    ("Steampunk", 20),
    ("Superhéroes", 11),
    ("Sobrenatural", 22),
    ("Suspenso", 14),
    ("Thriller", 12),
];

fn genre_calls(filters: &[FilterValue]) -> ResultOf<Vec<Value>> {
    let mut calls = vec![];
    for &(_, id) in GENRES {
        match field(filters, &format!("genre_{id}")) {
            "true" => calls.push(json!({"method":"toggleGenres","params":[id],"metadata":{}})),
            "false" | "" => {}
            _ => return Err(INVALID.into()),
        }
    }
    Ok(calls)
}

fn genre_results(s: &Site, doc: &Node, calls: Vec<Value>) -> ResultOf<BookPage> {
    let component = doc
        .select("div, section, main")?
        .into_iter()
        .find(|node| node.attr("wire:snapshot").is_some() && node.text().contains("Acción"))
        .ok_or(INVALID)?;
    let snapshot = component.attr("wire:snapshot").ok_or(INVALID)?;
    let reply = livewire(s, &csrf(doc)?, &snapshot, json!({}), Value::Array(calls))?;
    let html = reply["effects"]["html"].as_str().ok_or(INVALID)?;
    results(s, &document(html)?)
}

impl Reader for Akaya {
    fn direct_directory(&self) -> Option<&'static str> {
        Some("serie")
    }
    fn trailing_slash(&self) -> bool {
        false
    }
    fn filters(&self, _: &Site) -> Vec<FilterDef> {
        GENRES
            .iter()
            .map(|(label, id)| FilterDef::Toggle {
                id: format!("genre_{id}"),
                label: (*label).into(),
                default: false,
            })
            .collect()
    }
    fn browse(
        &self,
        s: &Site,
        listing: &str,
        page: u32,
        q: &str,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if q.is_empty() {
            let route = if listing == "popular" {
                "collection/6aadb3142d515"
            } else {
                "explorer/all"
            };
            let doc = s.get(&format!("{}/{route}?page={page}", s.base))?;
            if listing.is_empty() {
                let calls = genre_calls(filters)?;
                if !calls.is_empty() {
                    return genre_results(s, &doc, calls);
                }
            }
            return results(s, &doc);
        }
        if page != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let home = s.get(&format!("{}/", s.base))?;
        let component = home
            .select("div, section, form, header")?
            .into_iter()
            .find(|el| el.attr("wire:name").as_deref() == Some("home.input-search"))
            .ok_or(INVALID)?;
        let snapshot = component.attr("wire:snapshot").ok_or(INVALID)?;
        let r = livewire(
            s,
            &csrf(&home)?,
            &snapshot,
            json!({"search":q}),
            json!([{"method":"$commit","params":[],"metadata":{"type":"model.live"}}]),
        )?;
        let html = r["effects"]["html"].as_str().ok_or(INVALID)?;
        let mut page = results(s, &document(html)?)?;
        page.has_next_page = false;
        Ok(page)
    }

    fn details(&self, s: &Site, key: &str) -> ResultOf<BookDetails> {
        series(s, key)?;
        let doc = s.get(key)?;
        let authors = values(&doc, "a[href*='/user/'] .truncate")?;
        let mut genres = vec![];
        for el in doc.select("div:has(> span)")? {
            if text(&el, "span")?.as_deref() == Some("Géneros") {
                genres.extend(values(&el, "ul li span")?);
            }
        }
        let cover_url = attr(&doc, "meta[property='og:image']", "content")?
            .and_then(|url| s.catalog_cover(url.replace("/chapters/", "/content/")));
        Ok(BookDetails {
            key: key.into(),
            title: text(&doc, "header.masthead .serie-head-title")?.ok_or(INVALID)?,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            status: text(&doc, "span.text-sm.whitespace-nowrap")?,
            description: text(&doc, "p.text-gray-500.text-sm")?,
            cover_url,
            genres,
        })
    }

    fn chapters(&self, s: &Site, key: &str) -> ResultOf<Vec<ChapterItem>> {
        series(s, key)?;
        let doc = s.get(key)?;
        let mut rows = vec![];
        let mut seen = BTreeSet::new();
        collect(s, &doc, &mut seen, &mut rows)?;
        let snapshot = doc
            .select("div, section, main")?
            .into_iter()
            .filter_map(|e| e.attr("wire:snapshot"))
            .find(|snapshot| snapshot.contains("serie.index"));
        if let Some(mut snapshot) = snapshot {
            let token = csrf(&doc)?;
            for page in 2..=12 {
                let r = livewire(
                    s,
                    &token,
                    &snapshot,
                    json!({}),
                    json!([{"method":"gotoPage","params":[page,"page"],"metadata":{}}]),
                )?;
                let html = r["effects"]["html"].as_str().ok_or(INVALID)?;
                let chunk = document(html)?;
                if collect(s, &chunk, &mut seen, &mut rows)? == 0 {
                    if next(&chunk)? {
                        return Err(INVALID.into());
                    }
                    break;
                }
                if page == 12 {
                    return Err(LIMIT.into());
                }
                snapshot = r["snapshot"].as_str().ok_or(INVALID)?.to_owned();
            }
        } else if next(&doc)? || doc.select_first("#chapters-container")?.is_none() {
            return Err(INVALID.into());
        }
        for (i, row) in rows.iter_mut().enumerate() {
            row.title = format!("Cap {}", i + 1);
        }
        rows.reverse();
        Ok(rows)
    }

    fn images(&self, s: &Site, key: &str) -> ResultOf<Vec<String>> {
        chapter(s, key)?;
        let response = s.request(HostHttpRequest::get(key))?;
        let doc = document(&response.body)?;
        if doc.select_first(".chapter-locked, .paywall")?.is_some() {
            return Err("source.subscription".into());
        }
        let mut urls = vec![];
        let mut seen = BTreeSet::new();
        for node in doc.select("img")? {
            for attribute in ["src", "data-src", "data-original", "data-lazy-src"] {
                let Some(raw) = node.attr(attribute) else {
                    continue;
                };
                let Ok(url) = absolute(key, &raw) else {
                    continue;
                };
                let host = origin(&url)?;
                if host == MEDIA || (host == s.origin && url.contains("/chapters/")) {
                    if seen.insert(url.clone()) {
                        urls.push(url)
                    }
                    break;
                }
            }
        }
        if urls.len() > 1024 {
            return Err(LIMIT.into());
        }
        if urls.is_empty() {
            chapter_data(&response.body)
        } else {
            Ok(urls)
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Akaya>);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn genres_are_bound_to_registered_options() {
        let selected = |id: &str| FilterValue {
            id: id.into(),
            value: "true".into(),
        };
        let calls = genre_calls(&[
            selected("genre_35"),
            selected("genre_9"),
            selected("genre_9999"),
        ])
        .expect("registered genres");
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["params"], json!([9]));
        assert_eq!(calls[1]["params"], json!([35]));
    }

    #[test]
    fn json_fallback_is_ordered_and_scoped() {
        let pages=chapter_data(r#"<script>var chapterData = {"images":[{"image":"b.jpg","order_sort":2},{"image":"a.jpg","order_sort":1}]};</script>"#).expect("page plan");
        assert_eq!(
            pages,
            [
                format!("{MEDIA}/chapters/a.jpg"),
                format!("{MEDIA}/chapters/b.jpg")
            ]
        );
        assert!(chapter_data(r#"var chapterData = {"images":[{"image":"../a.jpg"}]}"#).is_err());
    }
}
