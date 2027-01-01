// SPDX-License-Identifier: Apache-2.0
// Keiyoushi English comic archives. Strip identifiers point back into the
// archive so a refresh can recover the image without storing an expiring URL.
use super::*;
use serde_json::Value;
include!("../mihon_mangathemesia/html.rs");

pub const RELATED: Option<Related> = None;
pub fn direct() -> Option<LinkHandler> {
    None
}
pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn archive() -> Reply<Value> {
    // A trailing analytics script is unrelated to Next's build ID.
    let doc = document(&format!("{BASE}/comics"))?;
    // Next may already include the archive in the current public page.
    if let Some(script) = doc.select_first("script#__NEXT_DATA__")?
        && let Ok(mut state) = serde_json::from_str::<Value>(&script.text())
    {
        let archive = state["props"]["pageProps"]["comicArchiveData"].take();
        if archive.as_object().is_some_and(|years| !years.is_empty()) {
            return Ok(archive);
        }
    }
    let mut build = None;
    for script in doc.select("head > script[src]")? {
        let Some(src) = script.attr("src") else {
            continue;
        };
        let Some((_, tail)) = src.split_once("/_next/static/") else {
            continue;
        };
        let Some((id, file)) = tail.split_once('/') else {
            continue;
        };
        if matches!(
            file.split('?').next(),
            Some("_buildManifest.js" | "_ssgManifest.js")
        ) && !id.is_empty()
            && id.len() <= 128
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            build = Some(id.to_owned());
            break;
        }
    }
    let id = build.ok_or(INVALID)?;
    let json = get(&format!("{BASE}/_next/data/{id}/comics.json"))?;
    let mut v: Value = serde_json::from_str(&json).map_err(|_| INVALID)?;
    Ok(v["pageProps"]["comicArchiveData"].take())
}

fn archive_key(raw: &str) -> Reply<String> {
    let url = link(BASE, raw)?;
    if url.to_ascii_lowercase().contains("%3f") {
        return Err(INVALID.into());
    }
    let key = url.replace('?', "%3F");
    path(&key)?;
    Ok(key)
}

fn museum(listing: &str, q: &str, n: u32) -> Reply<BookPage> {
    let search = listing == "search";
    let doc = if search {
        const BOUNDARY: &str = "omnira-comic-terms";
        if q.contains(BOUNDARY) || q.contains(['\r', '\n']) {
            return Err(INVALID.into());
        }
        let body = format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"terms\"\r\n\r\n{q}\r\n--{BOUNDARY}--\r\n"
        );
        let mut req = HostHttpRequest::post(format!("{BASE}/index.php?ACT=dosearch"), body);
        req.headers.insert(
            "Content-Type".into(),
            format!("multipart/form-data; boundary={BOUNDARY}"),
        );
        Node::parse(&response(http::request(&req)?)?)?
    } else {
        let tab = if listing == "latest" {
            "latest"
        } else {
            "topdl"
        };
        document(&format!(
            "{BASE}/stats.php?ACT={tab}&start={}00&limit=100",
            n - 1
        ))?
    };
    let mut books = vec![];
    for row in doc.select(if search {
        "#search-results tbody > tr"
    } else {
        "tbody > .mainrow"
    })? {
        let Some(a) = row.select_first(if search { "td > a" } else { "a" })? else {
            continue;
        };
        books.push(BookItem {
            key: archive_key(&a.attr("href").ok_or(INVALID)?)?,
            title: a.text(),
            author: None,
            cover_url: cover(BASE, row.select_first("img")?.and_then(|s| s.attr("src"))),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: !search && doc.select_first("img[alt=Next]")?.is_some(),
    })
}

fn strips() -> Reply<Vec<BookItem>> {
    let mut books = vec![];
    match SLUG {
        "supermega" | "solarandsundry" => {
            let mega = SLUG == "supermega";
            books.push(BookItem{key:format!("{BASE}/{}",if mega{"%3Fi=1"}else{"page"}),title:NAME.into(),
                author:(!mega).then(||"Ewan Breakey".into()),
                cover_url:Some(if mega {format!("{BASE}/runningman.png")} else {
                    "https://imagedelivery.net/zthi1l8fKrUGB5ig08mq-Q/de292ba7-f164-4f43-ec17-1876a7a44600/public".into()
                })});
        }
        "explosm" => {
            let years = archive()?;
            for year in years.as_object().ok_or(INVALID)?.keys().rev() {
                if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
                    continue;
                }
                books.push(BookItem{key:format!("{BASE}/comics/{year}"),title:format!("C&H {year}"),
                    author:Some("Explosm.net".into()),
                    cover_url:Some("https://vhx.imgix.net/vitalyuncensored/assets/13ea3806-5ebf-4987-bcf1-82af2b689f77/S2E4_Still1.jpg".into())});
            }
        }
        "clonemanga" => {
            let doc = document(&format!("{BASE}/viewer_landing.php"))?;
            for row in doc.select(".comicPreviewContainer")? {
                books.push(clone_entry(&row)?);
            }
        }
        "snafucomic" => {
            let doc = document(&format!("{BASE}/all-comics"))?;
            for a in doc.select("a[href]:has(img)")? {
                let Some(key) = a
                    .attr("href")
                    .and_then(|s| link(BASE, s.trim_end_matches('/')).ok())
                else {
                    continue;
                };
                if path(&key).is_err() || path(&key)?.contains('/') {
                    continue;
                }
                let img = first(&a, "img")?;
                let (title, by) =
                    if let Some(title) = a.select_first(".home-tile-info > .home-tile-title")? {
                        let by = a
                            .select_first(".home-tile-info > .home-tile-author")?
                            .map(|author| author.text())
                            .and_then(|text| {
                                let text = text.trim();
                                let name = text.strip_prefix("by ").unwrap_or(text).trim();
                                (!name.is_empty()).then(|| name.to_owned())
                            });
                        (title.text().trim().to_owned(), by)
                    } else {
                        let text = a.text();
                        let Some((title, author)) = text.split_once(" by ") else {
                            continue;
                        };
                        (title.to_owned(), Some(author.into()))
                    };
                let title = img.attr("alt").filter(|s| !s.is_empty()).unwrap_or(title);
                if title.is_empty() {
                    continue;
                }
                books.push(BookItem {
                    key,
                    title,
                    author: by,
                    cover_url: cover(BASE, img.attr("src")),
                });
            }
        }
        _ => return Err(UNSUPPORTED.into()),
    }
    Ok(books)
}

pub fn browse(listing: &str, q: &str, n: u32, _: &[FilterValue]) -> Reply<BookPage> {
    if SLUG == "digitalcomicmuseum" {
        return museum(listing, q, n);
    }
    if n > 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let term = q.to_lowercase();
    let mut books = strips()?;
    books.retain(|v| {
        v.title.to_lowercase().contains(&term)
            || v.author
                .as_ref()
                .is_some_and(|s| s.to_lowercase().contains(&term))
    });
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn clone_entry(row: &Node) -> Reply<BookItem> {
    let key = archive_key(&first(row, "a")?.attr("href").ok_or(INVALID)?)?;
    let style = first(row, ".comicPreview")?
        .attr("style")
        .unwrap_or_default();
    let image = style
        .find("site/themes")
        .and_then(|i| style[i..].split_once(')'))
        .map(|(s, _)| s.trim_end_matches(['\'', '"']).to_string());
    Ok(BookItem {
        key,
        title: first(row, "h3")?.text(),
        author: Some("Dan Kim".into()),
        cover_url: cover(BASE, image),
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    if SLUG == "clonemanga" {
        let doc = document(&format!("{BASE}/viewer_landing.php"))?;
        for row in doc.select(".comicPreviewContainer")? {
            let item = clone_entry(&row)?;
            if item.key == key {
                return Ok(BookDetails {
                    key: item.key,
                    title: item.title,
                    cover_url: item.cover_url,
                    author: item.author,
                    genres: vec![],
                    description: row.select_first("h4")?.map(|n| n.text()),
                    status: None,
                });
            }
        }
        return Err(DENIED.into());
    }
    if SLUG == "digitalcomicmuseum" {
        let doc = document(&key.replace("%3F", "?"))?;
        let header = first(&doc, ".tableborder")?;
        let mut description = None;
        for table in doc.select(".tableborder")? {
            if table
                .select_first("#catname")?
                .is_some_and(|t| t.text() == "Description")
            {
                description = table.select_first("table")?.map(|n| n.text());
            }
        }
        return Ok(BookDetails {
            key: key.into(),
            title: first(&header, "#catname")?.text(),
            description,
            cover_url: cover(
                BASE,
                header
                    .select_first("table img")?
                    .and_then(|img| img.attr("src")),
            ),
            author: None,
            status: None,
            genres: vec![],
        });
    }
    let item = strips()?
        .into_iter()
        .find(|v| v.key == key)
        .ok_or(INVALID)?;
    let solar = SLUG == "solarandsundry";
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: item.author,
        genres: vec![],
        description: solar
            .then(|| "a sci-fi horror webcomic about life blooming against all odds".into()),
        status: solar.then(|| "Ongoing".into()),
    })
}

fn annual_strips<'a>(v: &'a Value, year: &str) -> Reply<Vec<&'a Value>> {
    let mut entries: Vec<_> = v[year]
        .as_object()
        .ok_or(INVALID)?
        .values()
        .flat_map(|m| m.as_array().into_iter().flatten())
        .collect();
    entries.sort_by_cached_key(|v| v["publish_at"].as_str().unwrap_or_default().to_owned());
    Ok(entries)
}

fn day(v: &Value, field: &str) -> Option<i64> {
    v[field].as_str().and_then(|s| utilities::date(s).ok())
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let mut rows = vec![];
    match SLUG {
        "snafucomic" => {
            let series = path(key)?;
            if series.contains('/') {
                return Err(DENIED.into());
            }
            let url = format!("{key}/archive");
            let doc = document(&url)?;
            let prefix = format!("{key}/");
            for a in doc.select("a[href]")? {
                let Some(target) = a
                    .attr("href")
                    .and_then(|s| link(&url, &s).ok())
                    .filter(|s| s.starts_with(&prefix) && s != &url)
                else {
                    continue;
                };
                if target == prefix || path(&target).is_err() {
                    continue;
                }
                let title = a.text();
                let title = if title.is_empty() {
                    target.rsplit('/').next().ok_or(INVALID)?.into()
                } else {
                    title
                };
                rows.push(chapter(target, title)?);
            }
            if rows.is_empty() {
                let series_prefix = format!("{series}/");
                for option in doc.select("select option[value]")? {
                    let Some(v) = option.attr("value").filter(|v| !v.trim().is_empty()) else {
                        continue;
                    };
                    // The current archive uses site-relative values, while older
                    // archives used chapter-relative strip names.
                    let raw = v.trim();
                    let base = if raw.starts_with(&series_prefix) {
                        BASE
                    } else {
                        &prefix
                    };
                    let target = link(base, raw)?;
                    if !target.starts_with(&prefix)
                        || target == url
                        || target == prefix
                        || path(&target).is_err()
                    {
                        continue;
                    }
                    let name = option.text();
                    rows.push(chapter(target, if name.is_empty() { v } else { name })?);
                }
            }
            rows.reverse();
        }
        "digitalcomicmuseum" => {
            let header = first(&document(&key.replace("%3F", "?"))?, ".tableborder")?;
            let url = first(&header, ".tablefooter a:first-of-type")?
                .attr("href")
                .ok_or(INVALID)?;
            let mut issue = chapter(archive_key(&url)?, first(&header, "#catname")?.text())?;
            let count = museum_links(&issue.key)?.len();
            issue.deferred = Some(DeferredGallery {
                count,
                image: museum_image,
            });
            rows.push(issue);
        }
        "solarandsundry" => {
            if path(key)? != "page" {
                return Err(DENIED.into());
            }
            let list: Value = serde_json::from_str(&get(key)?).map_err(|_| INVALID)?;
            for v in list.as_array().ok_or(INVALID)? {
                let index = v["page_number"].as_u64().ok_or(INVALID)?;
                let mut row = chapter(
                    format!("{key}/{index}"),
                    v["name"].as_str().ok_or(INVALID)?.into(),
                )?;
                row.date_upload = day(v, "published_at");
                row.number = Some(index as f32);
                rows.push(row);
            }
        }
        "explosm" => {
            let year = path(key)?.strip_prefix("comics/").ok_or(DENIED)?;
            if year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
                return Err(DENIED.into());
            }
            for v in annual_strips(&archive()?, year)? {
                let slug = v["slug"].as_str().ok_or(INVALID)?;
                let mut row = chapter(
                    format!("{BASE}/comics/{slug}?work=comics/{year}"),
                    slug.into(),
                )?;
                if slug.is_empty() || slug.contains(['/', '?', '#']) {
                    return Err(INVALID.into());
                }
                let src = v["file_static"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or(v["file"].as_str())
                    .ok_or(INVALID)?;
                row.reader = Some(IndexedReader {
                    id: src.into(),
                    pages: archive_image,
                });
                row.number = Some((rows.len() + 1) as f32);
                row.date_upload = day(v, "publish_at");
                row.scanlator = v["author_name"].as_str().map(str::to_owned);
                rows.push(row);
            }
        }
        "clonemanga" | "supermega" => {
            let (start, last) = if SLUG == "supermega" {
                if path(key)? != "%3Fi=1" {
                    return Err(DENIED.into());
                }
                let prev = first(
                    &document(&format!("{BASE}/"))?,
                    "a:has([name=bigbuttonprevious])",
                )?
                .attr("href")
                .ok_or(INVALID)?;
                let n = prev
                    .split(['?', '&'])
                    .find_map(|s| s.strip_prefix("i=")?.parse::<u32>().ok())
                    .ok_or(INVALID)?;
                (format!("{BASE}/%3Fi="), n.checked_add(1).ok_or(LIMIT)?)
            } else {
                let response_data = http::get(local(&key.replace("%3F", "?"))?)?;
                let start = archive_key(&response_data.final_url)?;
                let doc = Node::parse(&response(response_data)?)?;
                // Use the fourth navigation target, independent of the script's position.
                let count = doc
                    .select("script")?
                    .iter()
                    .find_map(|node| {
                        node.outer_html()
                            .split("&page=")
                            .skip(1)
                            .filter_map(|s| s.split_once("&lang=")?.0.parse::<u32>().ok())
                            .nth(3)
                    })
                    .ok_or(INVALID)?;
                (format!("{start}&page="), count)
            };
            if last > 1600 {
                return Err(LIMIT.into());
            }
            for n in 1..=last {
                let mut row = chapter(format!("{start}{n}"), format!("Chapter {n}"))?;
                row.number = Some(n as f32);
                rows.push(row);
            }
        }
        _ => return Err(UNSUPPORTED.into()),
    }
    if SLUG == "solarandsundry" {
        rows.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    if matches!(
        SLUG,
        "solarandsundry" | "supermega" | "snafucomic" | "clonemanga"
    ) {
        for row in &mut rows {
            row.reader = Some(IndexedReader {
                id: String::new(),
                pages: listed_strip,
            });
        }
    }
    Ok(rows)
}

// Only issue-relative page ordinals cross invocations. Re-read the public
// preview links for every selected asset, never a caller-supplied image URL.
fn museum_links(key: &str) -> Reply<Vec<String>> {
    let url = key.replace("%3F", "?");
    let rows = document(&url)?.select(".reader-page-list a.reader-page-link")?;
    if rows.is_empty() {
        return Err(INVALID.into());
    }
    if rows.len() > 512 {
        return Err(LIMIT.into());
    }
    rows.iter()
        .map(|a| link(&url, &a.attr("href").ok_or(INVALID)?))
        .collect()
}

fn museum_page(page: &str) -> Reply<String> {
    let image = first(&document(page)?, "img.reader-page-image")?
        .attr("src")
        .ok_or(INVALID)?;
    absolute(page, &image)
}

fn museum_image(key: &str, n: usize) -> Reply<String> {
    let links = museum_links(key)?;
    museum_page(links.get(n.checked_sub(1).ok_or(DENIED)?).ok_or(DENIED)?)
}

fn archive_image(_: &str, src: &str) -> Reply<Vec<String>> {
    Ok(vec![absolute("https://files.explosm.net/comics/", src)?])
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    if SLUG == "digitalcomicmuseum" {
        let links = museum_links(key)?;
        if links.len() > 12 {
            return Err(LIMIT.into());
        }
        return links.iter().map(|page| museum_page(page)).collect();
    }
    // Legacy requests arrive without a selected index row. Recover the parent
    // and require a current member before requesting the strip itself.
    let parent = match SLUG {
        "explosm" => key.split_once("?work=").ok_or(DENIED)?.1,
        "solarandsundry" => "page",
        "supermega" => "%3Fi=1",
        "snafucomic" => path(key)?.split_once('/').ok_or(DENIED)?.0,
        "clonemanga" => path(key)?.rsplit_once("&page=").ok_or(DENIED)?.0,
        _ => return Err(UNSUPPORTED.into()),
    };
    let work = format!("{BASE}/{parent}");
    let rows = chapters(&work)?;
    let row = rows
        .iter()
        .find(|r| r.key == key)
        .or_else(|| {
            if SLUG != "snafucomic" {
                return None;
            }
            // Earlier builds emitted a doubled series prefix for site-relative
            // options. Keep those keys readable only for a current chapter.
            let old_prefix = format!("{work}/{parent}/");
            let rest = key.strip_prefix(&old_prefix)?;
            let canonical = format!("{work}/{rest}");
            rows.iter().find(|r| r.key == canonical)
        })
        .ok_or(DENIED)?;
    let selected = row.reader.as_ref().ok_or(INVALID)?;
    (selected.pages)(&row.key, &selected.id)
}

fn listed_strip(key: &str, _: &str) -> Reply<Vec<String>> {
    let url = key.replace("%3F", "?");
    if SLUG == "solarandsundry" {
        let v: Value = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
        let n = path(key)?
            .strip_prefix("page/")
            .ok_or(DENIED)?
            .parse::<u64>()
            .map_err(|_| DENIED)?;
        if v["page_number"].as_u64() != Some(n) {
            return Err(DENIED.into());
        }
        return Ok(vec![absolute(
            BASE,
            v["image_url"].as_str().ok_or(INVALID)?,
        )?]);
    }
    let doc = document(&url)?;
    let selector = match SLUG {
        "clonemanga" => ".subsectionContainer img",
        "supermega" => "img[border='4']",
        "snafucomic" => "img[src*='/comics/']",
        _ => return Err(UNSUPPORTED.into()),
    };
    doc.select(selector)?
        .iter()
        .take(if SLUG == "clonemanga" { 1 } else { usize::MAX })
        .map(|i| absolute(&url, &i.attr("src").ok_or(INVALID)?))
        .collect()
}
