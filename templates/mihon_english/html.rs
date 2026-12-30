// SPDX-License-Identifier: Apache-2.0
// English standalone sources that publish ordinary catalog, series and chapter
// HTML. Every route, selector and field is declared by the corresponding guest.
use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/calendar.rs");

include!("html_details.rs");

pub const RELATED: Option<Related> = match SLUG.as_bytes() {
    b"weebcentral" | b"manhwa210" | b"manhwa18dash" | b"toondex" | b"mangacherri"
    | b"mangastash" => Some(related_books),
    _ => None,
};
include!("html_links.rs");
pub fn direct() -> Option<LinkHandler> {
    Some(open_series)
}

include!("html_facets.rs");
#[path = "mangageko.rs"]
mod mangageko;

pub fn filters() -> Vec<FilterDef> {
    if SLUG == "mangarawclub" {
        return mangageko::filters();
    }
    if let Some(fields) = search_controls() {
        return fields;
    }
    CHOICES
        .iter()
        .map(|&(key, caption, values)| {
            let mut labels = vec!["-"];
            labels.extend(values.iter().map(|v| v.0));
            choice(key, caption, &labels)
        })
        .collect()
}

fn node(root: &Node, selector: &str) -> Reply<Option<Node>> {
    if selector.is_empty() {
        Ok(None)
    } else {
        root.select_first(selector)
    }
}

fn text(root: &Node, selector: &str) -> Reply<Option<String>> {
    if selector.is_empty() {
        return Ok(None);
    }
    let (selector, attribute) = selector.split_once('@').unwrap_or((selector, ""));
    let child = node(root, if selector == "." { "" } else { selector })?;
    let found = if selector == "." {
        root
    } else if let Some(n) = child.as_ref() {
        n
    } else {
        return Ok(None);
    };
    let raw = if attribute.is_empty() {
        Some(found.text())
    } else {
        attribute
            .split('|')
            .find_map(|a| found.attr(a).filter(|v| !v.trim().is_empty()))
    };
    Ok(raw.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()))
}

fn href(root: &Node, selector: &str, base: &str) -> Reply<String> {
    let raw = if selector == "." {
        root.attr("href")
    } else {
        first(root, selector)?.attr("href")
    };
    directory_href(base, &raw.ok_or(INVALID)?)
}

fn route(template: &str, n: u32, q: &str, f: &[FilterValue]) -> String {
    let page = if n == 1 {
        String::new()
    } else {
        format!("page/{n}/")
    };
    let mut route = template
        .replace(
            "{fox}",
            &if n == 1 {
                String::new()
            } else {
                format!("{n}.html")
            },
        )
        .replace("{wp}", &page)
        .replace("{wpbare}", page.trim_end_matches('/'))
        .replace(
            "{paged}",
            &if n == 1 {
                String::new()
            } else {
                format!("&paged={n}")
            },
        )
        .replace(
            "{pagequery}",
            &if n == 1 {
                String::new()
            } else {
                format!("?page={n}")
            },
        )
        .replace(
            "{pathpage}",
            &if n == 1 {
                String::new()
            } else {
                format!("/{n}")
            },
        )
        .replace("{n}", &n.to_string())
        .replace("{offset}", &((n - 1) * 32).to_string())
        .replace("{q}", &encode(q))
        .replace(
            "{slug}",
            &encode(&q.split_whitespace().collect::<Vec<_>>().join("-")),
        )
        .replace("{next}", &(n + 1).to_string())
        .replace("{page}", if n > 1 { "{num}" } else { "" })
        .replace("{num}", &format!("&page={n}"));
    for &(key, _, values) in CHOICES {
        let selected = field(f, key);
        if let Some((_, wire)) = values.iter().find(|p| p.0 == selected) {
            route.push(if route.contains('?') { '&' } else { '?' });
            route.push_str(&format!(
                "{}={}",
                encode(key.split(':').next().unwrap_or(key)),
                encode(wire)
            ));
        }
    }
    format!("{BASE}{route}")
}

include!("html_routes.rs");
include!("reader_data.rs");

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    if SLUG == "manhwa18dash" {
        return dash_catalog(listing, q, f);
    }
    if SLUG == "mahouirexnohentaikarte" {
        let item = BookItem {
            key: format!("{BASE}/manga/mahoui-rex-no-hentai-karte/"),
            title: "Mahoui Rex no Hentai Karte".into(),
            author: None,
            cover_url: Some(format!("{BASE}/storage/manga/cover.webp")),
        };
        let books = if item.title.to_lowercase().contains(&q.to_lowercase()) {
            vec![item]
        } else {
            vec![]
        };
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let index = match listing {
        "popular" => 0,
        "latest" => 1,
        _ => 2,
    };
    let directory = if SLUG == "mangarawclub" && index == 2 {
        mangageko::directory(q, n, f)?
    } else {
        None
    };
    let layout = if directory.is_some()
        || (matches!(SLUG, "mangademon" | "mangastash") && index == 2 && q.is_empty())
    {
        0
    } else {
        index
    };
    let [template, selector, anchor, caption, poster, next] = LISTS[layout];
    let template = if SLUG == "ninkocomics" && index == 2 && q.is_empty() {
        "/comics/"
    } else if SLUG == "hdporncomics" && index == 2 && field(f, "type") == "Manhwa" {
        "/manhwa/{wp}"
    } else if SLUG == "bbato" && index == 1 && n == 1 {
        "/updated"
    } else if SLUG == "manhuaplustop" && index == 2 && q.is_empty() {
        "/filter/{n}/"
    } else if SLUG == "heytoon" && index == 2 && q.is_empty() {
        LISTS[1][0]
    } else if SLUG == "mangafreak" && index == 1 && n == 1 {
        "/Latest_Releases"
    } else {
        template
    };
    let url = if let Some(url) = directory {
        url
    } else if index == 2
        && let Some(custom) = search_route(q, n, f)?
    {
        custom
    } else if SLUG == "hentaihere" && q.is_empty() && index != 1 {
        let mut path = String::from("/browse");
        for &(key, _, values) in CHOICES {
            if let Some((_, v)) = values.iter().find(|(name, _)| *name == field(f, key)) {
                if key == "category" {
                    path = format!("/category/{v}");
                } else {
                    path.push_str(&format!("/{v}"));
                }
            } else if key == "sort" {
                path.push_str("/most-viewed");
            }
        }
        if n > 1 {
            path.push_str(&format!("/page-{n}"));
        }
        format!("{BASE}{path}")
    } else {
        route(
            template,
            n,
            q,
            if index == 2
                && SLUG != "hentaihere"
                && SLUG != "hdporncomics"
                && (SLUG != "ninkocomics" || q.is_empty())
            {
                f
            } else {
                &[]
            },
        )
    };
    if SLUG == "mangayi" || (SLUG == "heytoon" && !q.is_empty()) {
        return catalog_json(&url, n, index, q);
    }
    if SLUG == "kuramanga" && index == 2 {
        return kura_catalog(&url, n);
    }
    let mut more = None;
    let doc = if SLUG == "mangarawclub" && layout != 2 {
        let data: Value = serde_json::from_str(&get(&url)?).map_err(|_| INVALID)?;
        if data["page"].as_u64() != Some(u64::from(n)) {
            return Err(INVALID.into());
        }
        more = Some(u64::from(n) < data["num_pages"].as_u64().ok_or(INVALID)?);
        Node::parse(data["results_html"].as_str().ok_or(INVALID)?)?
    } else if SLUG == "cutiecomics" && index == 2 {
        if q.trim().chars().count() < 4 {
            return Err(INVALID.into());
        }
        let form = format!(
            "do=search&subaction=search&full_search=0&search_start={n}&result_from={}&story={}",
            (n - 1) * 20 + 1,
            encode(q)
        );
        Node::parse(&submit(&url, form, "application/x-www-form-urlencoded")?)?
    } else {
        document(&url)?
    };
    let mut books = vec![];
    let local_search = index == 2
        && SLUG != "mangarawclub"
        && !template.contains("{q}")
        && !template.contains("{slug}");
    let query = q.to_lowercase();
    let grid = if SLUG == "mangapill" && index == 0 {
        doc.select("div:has(> h4):has(> .grid)")?
            .into_iter()
            .find(|v| {
                text(v, "h4")
                    .ok()
                    .flatten()
                    .is_some_and(|s| s.contains("Trending"))
            })
    } else {
        None
    };
    let blocks = if SLUG == "mangapill" && index == 0 {
        grid.as_ref().ok_or(INVALID)?
    } else {
        &doc
    };
    let mut selected = if SLUG == "kuramanga" && index == 0 {
        let mut links = vec![];
        for section in doc.select("section:has(h2)")? {
            if text(&section, "h2")?.is_some_and(|s| s.contains("Popular")) {
                links.extend(section.select("a.sp-card")?);
            }
        }
        links
    } else if SLUG == "heytoon" && index == 0 {
        let mut links = vec![];
        for section in doc.select("section[class*=slider]")? {
            let heading = text(&section, "h2")?.unwrap_or_default().to_lowercase();
            if heading.contains("popular") || heading.contains("trending") {
                links.extend(section.select("a")?);
            }
        }
        links
    } else {
        blocks.select(selector)?
    };
    if SLUG == "luminaretranslations" {
        let by = if index == 0 {
            "data-views"
        } else {
            "data-updated"
        };
        selected.sort_by_cached_key(|s| {
            std::cmp::Reverse(s.attr(by).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0))
        });
    }
    for row in selected {
        if SLUG == "hentaidad" && text(&row, ".archive-card-type")?.as_deref() != Some("Gallery") {
            continue;
        }
        let Some(title) = text(&row, caption)? else {
            continue;
        };
        let title = if SLUG == "ohjoysextoy" {
            title.split(" by").next().unwrap_or_default().into()
        } else {
            title
        };
        if local_search
            && !title.to_lowercase().contains(&query)
            && !(SLUG == "luminaretranslations"
                && row
                    .attr("data-search")
                    .is_some_and(|v| v.to_lowercase().contains(&query)))
        {
            continue;
        }
        let Ok(mut key) = href(&row, anchor, &url) else {
            continue;
        };
        if matches!(SLUG, "myadultcomics" | "mangademon") {
            key = key.replace('?', "%3F");
        }
        books.push(BookItem {
            key,
            title,
            author: None,
            cover_url: card_cover(&url, &row, poster, false)?,
        });
    }
    let single = index == 2
        && (SLUG == "mangafox"
            || (SLUG == "mangastash" && q.is_empty() && !field(f, "list").is_empty()));
    let has_next_page = if single {
        false
    } else if let Some(more) = more {
        more
    } else if SLUG == "mangatown" {
        doc.select_first("div.next-page a.next:not([href^=javascript])")?
            .is_some()
            || doc
                .select(".page-nav a:not([href^=javascript])")?
                .iter()
                .any(|a| a.text().to_lowercase().contains("next"))
    } else if SLUG == "hentaifc" && index == 2 {
        false
    } else if SLUG == "mangamob" && index != 1 {
        !books.is_empty()
    } else if SLUG == "manhwa210" {
        doc.select_first(&format!("a.page-link[href*='page={}']", n + 1))?
            .is_some()
    } else if let Some((selector, word)) = next.split_once('|') {
        doc.select(selector)?
            .iter()
            .any(|n| n.text().contains(word))
    } else {
        node(&doc, next)?.is_some()
    };
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    details_from(key, series(key)?)
}

fn details_from(key: &str, doc: Node) -> Reply<BookDetails> {
    let [title, poster, author, summary, status, genres] = INFO;
    let name = if title == "$slug" {
        path(key)?
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .ok_or(INVALID)?
            .replace(['-', '_'], " ")
    } else {
        text(&doc, title)?.ok_or(INVALID)?
    };
    let genres = if genres.is_empty() {
        vec![]
    } else {
        doc.select(genres)?
            .iter()
            .map(|n| n.text().trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let mut book = BookDetails {
        key: key.into(),
        title: name,
        cover_url: card_cover(key, &doc, poster, true)?,
        author: text(&doc, author)?,
        description: text(&doc, summary)?,
        status: text(&doc, status)?,
        genres,
    };
    if SLUG == "mangarawclub" {
        mangageko::details(&doc, &mut book)?;
    } else {
        details_fields(&doc, &mut book)?;
    }
    Ok(book)
}

fn series(key: &str) -> Reply<Node> {
    if matches!(SLUG, "myadultcomics" | "mangademon") {
        document(&key.replace("%3F", "?"))
    } else if SLUG == "mahouirexnohentaikarte" {
        document(&format!("{BASE}/"))
    } else if SLUG == "mangabolt" {
        document(&format!("{key}?chapters=all"))
    } else {
        document(key)
    }
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let [selector, anchor, caption, when] = INDEX;
    if SLUG == "mymangalist" {
        return chapter_groups(key);
    }
    if SLUG == "luminaretranslations" {
        return volumes(key);
    }
    if SLUG == "hentaitnt" {
        return public_cards(key);
    }
    if SLUG == "bbato" {
        return bato_index(key);
    }
    if SLUG == "hentaifc" {
        return gallery_index(key);
    }
    let chapter_index =
        (SLUG == "mangarawclub").then(|| format!("{}/all-chapters/", key.trim_end_matches('/')));
    let mut doc = if let Some(url) = &chapter_index {
        document(url)?
    } else if SLUG == "weebcentral" {
        let id = path(key)?
            .strip_prefix("series/")
            .and_then(|p| p.split('/').next())
            .ok_or(DENIED)?;
        document(&format!("{BASE}/series/{id}/full-chapter-list"))?
    } else {
        series(key)?
    };
    if SLUG == "mangatown"
        && doc
            .select("div.chapter_content")?
            .iter()
            .any(|s| s.text().contains("has been licensed"))
    {
        return Err(DENIED.into());
    }
    let mut rows = vec![];
    if (SLUG == "mangahen" && doc.select_first("div.gap-1 > ul")?.is_none())
        || (SLUG == "hdporncomics" && !path(key)?.starts_with("manhwa/"))
    {
        return Ok(vec![chapter(key.into(), "Chapter".into())?]);
    }
    if selector == "$one" {
        if SLUG == "hentaidad" && doc.select_first(PICTURES)?.is_none() {
            return Err(DENIED.into());
        }
        let mut item = chapter(key.into(), text(&doc, caption)?.ok_or(INVALID)?)?;
        item.date_upload = text(&doc, when)?.and_then(|s| upload_date(&s, None, DAY_FIRST));
        rows.push(item);
        return Ok(rows);
    }
    for index in 0..8 {
        for row in doc.select(selector)? {
            let Some(mut name) = text(&row, caption)?.or_else(|| {
                if SLUG == "manhwa18" {
                    row.attr("title")
                } else {
                    None
                }
            }) else {
                continue;
            };
            if SLUG == "mangarawclub" {
                name = format!("Chapter {}", name.trim_end_matches("-eng-li"));
            }
            if SLUG == "tcbscans" {
                let number = name.split_whitespace().next_back().unwrap_or_default();
                if number.parse::<f32>().is_ok() {
                    name = format!("Chapter {number}");
                }
                if let Some(sub) = text(&row, ".text-gray-500")? {
                    name.push_str(&format!(": {sub}"));
                }
            }
            if SLUG == "mangastash"
                && let Some(sub) = text(&row, ".chapter-title")?
            {
                name.push_str(&format!(" - {sub}"));
            }
            if SLUG == "keroscans" {
                name = format!("Chapter {name}");
            }
            let mut target = match SLUG {
                "nuxscans" => {
                    let Some(raw) = row.attr("href") else {
                        continue;
                    };
                    let Some(target) = nux_key(key, &raw)? else {
                        continue;
                    };
                    target
                }
                "hentaihere" => link(key, &row.attr("data-read").ok_or(INVALID)?)?,
                "manhwa18dash" => format!(
                    "{}/chapter-{}",
                    key.trim_end_matches('/'),
                    row.attr("data-ch").ok_or(INVALID)?
                ),
                "mangademon" => href(&row, anchor, key)?.replace('?', "%3F"),
                _ => href(&row, anchor, chapter_index.as_deref().unwrap_or(key))?,
            };
            if SLUG == "ninkocomics" {
                target.push_str(&format!("?work={}", path(key)?));
            }
            let mut entry = chapter(target, name)?;
            if SLUG == "mangahen" {
                entry.number = entry
                    .title
                    .trim_start_matches('#')
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok());
            }
            if SLUG == "mangastash" {
                entry.number = row.attr("data-num").and_then(|s| s.parse().ok());
            }
            if SLUG == "weebcentral" {
                let official = row.select("img")?.iter().any(|i| {
                    i.attr("src")
                        .is_some_and(|s| s.to_lowercase().contains("official"))
                });
                entry.scanlator = Some(if official { "Official" } else { "Unknown" }.into());
            }
            if SLUG == "nuxscans" && entry.title.parse::<f32>().is_ok() {
                entry.title = format!("Chapter {}", entry.title);
            }
            entry.date_upload = text(&row, when)?.and_then(|s| {
                if SLUG == "manhwa18" {
                    let raw = s
                        .split_once('·')
                        .or_else(|| s.split_once('-'))
                        .map_or(s.as_str(), |p| p.1);
                    upload_date(raw.trim(), None, true)
                } else {
                    upload_date(&s, None, DAY_FIRST)
                }
            });
            rows.push(entry);
        }
        if SLUG == "keroscans" {
            if doc
                .select_first("#chapter-list div[data-chapter-more-wrap]")?
                .is_none()
            {
                break;
            }
            if index == 7 {
                return Err(LIMIT.into());
            }
            doc = document(&format!("{key}?page={}&partial=chapters", index + 2))?;
            continue;
        }
        if SLUG != "comichubfree" {
            break;
        }
        let Some(a) = doc.select_first("ul.pagination a[rel=next]:not(hidden)")? else {
            break;
        };
        if index == 7 {
            return Err(LIMIT.into());
        }
        doc = document(&href(&a, ".", key)?)?;
    }
    if SLUG == "mangahen" {
        rows.sort_by(|a, b| {
            a.number
                .unwrap_or_default()
                .total_cmp(&b.number.unwrap_or_default())
        });
    } else if REVERSE {
        rows.reverse();
    }
    if SLUG == "weebcentral" && rows.iter().any(|v| season_name(&v.title)) {
        for (index, entry) in rows.iter_mut().enumerate() {
            entry.number = Some((index + 1) as f32);
        }
    }
    Ok(rows)
}

// A second Blogspot site publishes the chapters. The local key carries
// an index binding, never a free-form host or a directly requested route.
const NUX_READER: &str = "https://nuxscans.blogspot.com";

fn nux_key(book: &str, raw: &str) -> Reply<Option<String>> {
    let raw = raw.split('#').next().unwrap_or_default().trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let Ok(url) = absolute(book, raw) else {
        return Ok(None);
    };
    let site = origin(&url)?;
    if site == SITE {
        return Ok(Some(url));
    }
    if site != NUX_READER || !ORIGINS.contains(&site) || url.contains("?work=") {
        return Ok(None);
    }
    let tail = url.strip_prefix(site).ok_or(DENIED)?;
    Ok(Some(format!("{SITE}/@nux{tail}?work={}", path(book)?)))
}

fn nux_pages(key: &str) -> Reply<Vec<String>> {
    let prefix = format!("{SITE}/@nux/");
    let (part, _) = key.split_once("?work=").ok_or(DENIED)?;
    let tail = part.strip_prefix(prefix.as_str()).ok_or(DENIED)?;
    let url = format!("{NUX_READER}/{tail}");
    if origin(&url)? != NUX_READER || !ORIGINS.contains(&NUX_READER) {
        return Err(DENIED.into());
    }
    let reply = http::get(&url)?;
    let base = reply.final_url.clone();
    let doc = Node::parse(&response_from(reply, NUX_READER)?)?;
    let mut images = vec![];
    for img in doc.select(PICTURES)? {
        let src = absolute(&base, &attr(&img, ATTRIBUTES).ok_or(INVALID)?)?;
        let lower = src.to_lowercase();
        if ["logo", "footer", "credit"]
            .iter()
            .any(|word| lower.contains(*word))
        {
            continue;
        }
        images.push(src);
    }
    Ok(images)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    if SLUG == "nuxscans" && key.starts_with(&format!("{SITE}/@nux/")) {
        return nux_pages(key);
    }
    if matches!(
        SLUG,
        "manhwax" | "hentaihere" | "yiffcomics" | "mymangalist" | "myadultcomics"
    ) {
        return embedded_pages(key);
    }
    if SLUG == "ninkocomics" {
        let url = key.split_once("?work=").ok_or(DENIED)?.0;
        let api = link(
            url,
            &text(&document(url)?, "[data-pages-url]@data-pages-url")?.ok_or(INVALID)?,
        )?;
        let data: Value = serde_json::from_str(&get(&api)?).map_err(|_| INVALID)?;
        return data["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|p| absolute(url, p["url"].as_str().ok_or(INVALID)?))
            .collect();
    }
    let key = if SLUG == "hentaitnt" {
        key.split_once("?work=").ok_or(DENIED)?.0
    } else {
        key
    };
    if SLUG == "hentaifc" {
        return gallery_images(key);
    }
    if matches!(SLUG, "mangahere" | "mangafox") {
        return mobile_reader(key);
    }
    if SLUG == "mangatown" {
        return town_reader(key);
    }
    let doc = if SLUG == "mangademon" {
        document(&key.replace("%3F", "?"))?
    } else if SLUG == "manhuaplustop" {
        image_list(key)?
    } else if SLUG == "weebcentral" {
        document(&format!(
            "{}/images?is_prev=False&reading_style=long_strip",
            key.trim_end_matches('/')
        ))?
    } else if SLUG == "comichubfree" {
        document(&format!("{}/all", key.trim_end_matches('/')))?
    } else {
        document(key)?
    };
    if node(&doc, LOCKED)?.is_some() {
        return Err(DENIED.into());
    }
    if SLUG == "hdporncomics" && !path(key)?.starts_with("manhwa/") {
        return doc
            .select("figure[itemprop=associatedMedia] a[itemprop=contentUrl]")?
            .iter()
            .map(|a| absolute(key, &a.attr("href").ok_or(INVALID)?))
            .collect();
    }
    let mut images = doc.select(PICTURES)?;
    if SLUG == "manhwa18dash" {
        let folder = key.rsplit_once("/chapter-").ok_or(INVALID)?.1;
        let img = images
            .first()
            .and_then(|n| attr(n, ATTRIBUTES))
            .ok_or(INVALID)?;
        if absolute(key, &img)?.split('/').nth(5) != Some(folder) {
            return Err(INVALID.into());
        }
    }
    if SLUG == "mangarawclub" {
        images.retain(|v| {
            !v.attr("src")
                .is_some_and(|s| s.contains("credits-mgeko.png"))
        });
    }
    if SLUG == "nuxscans" {
        images.retain(|img| {
            let url = img.attr("src").unwrap_or_default().to_lowercase();
            !["logo", "footer", "credit"]
                .iter()
                .any(|word| url.contains(*word))
        });
    }
    if images.is_empty() {
        let fallback = match SLUG {
            "porncomix" => "div.entry-content img",
            "ilikecomix" => ".entry-content img",
            "xlecx" => "#content-1 > .imagegall23 > img",
            _ => return Err(INVALID.into()),
        };
        images = doc.select(fallback)?;
    }
    images
        .iter()
        .map(|node| {
            if SLUG == "onlythebesthentai"
                && let Some(set) = node.attr("srcset")
            {
                let largest = set
                    .split(',')
                    .filter_map(|v| {
                        let mut parts = v.split_whitespace();
                        let url = parts.next()?;
                        Some((parts.next()?.strip_suffix('w')?.parse::<u32>().ok()?, url))
                    })
                    .max_by_key(|p| p.0);
                if let Some((_, url)) = largest {
                    return absolute(key, url);
                }
            }
            let src = attr(node, ATTRIBUTES).ok_or(INVALID)?;
            let src = match SLUG {
                "myhentaigallery" => src.replace("/thumbnail/", "/original/").replace(' ', "%20"),
                "eggporncomics" => src.replace("thumb300_", ""),
                _ => src,
            };
            absolute(key, src.trim())
        })
        .collect()
}
