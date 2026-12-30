// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaReader.kt with MangaNow, RawOtaku and Jmanga overrides.
use super::*;
include!("../mihon_mangathemesia/genre_choices.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");

const IMG: &[&str] = &["data-lazy-src", "data-src", "data-url", "src"];

// The Japanese readers pad lazy attributes. Trim before testing for
// inline placeholders so the next published URL still gets a chance.
fn art(node: &Node) -> Option<String> {
    if LANG != "ja" {
        return attr(node, IMG);
    }
    IMG.iter()
        .filter_map(|key| node.attr(key))
        .map(|value| value.trim().to_owned())
        .find(|value| !value.is_empty() && !value.to_ascii_lowercase().starts_with("data:"))
}

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

fn from_link(url: &str) -> Reply<BookDetails> {
    if SLUG != "jmanga" {
        return details(url);
    }
    let route = path(url)?
        .trim_end_matches('/')
        .strip_prefix("read/")
        .ok_or(DENIED)?;
    let mut parts = route.split('/');
    let slug = parts.next().filter(|s| !s.is_empty()).ok_or(DENIED)?;
    let suffix = if parts.next().is_some() { "-raw" } else { "" };
    details(&format!("{BASE}/read/{slug}{suffix}/"))
}

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![];
    for (id, options) in OPTIONS {
        if matches!(*id, "genre[]" | "genres") {
            genre_fields(
                &mut defs,
                options,
                id,
                if LANG == "ja" {
                    "ジャンル"
                } else {
                    "Genres"
                },
                4,
            );
            continue;
        }
        let values: Vec<_> = options.iter().map(|v| v.0).collect();
        defs.push(choice(id, id, &values));
    }
    if LANG == "en" {
        defs.push(input("sy", "Release year"));
    }
    defs
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let mut args = vec![];
    let segment = if !q.is_empty() {
        if LANG == "ja" {
            args.push(format!("q={}", encode(q)));
            ""
        } else {
            args.push(format!("keyword={}", encode(q)));
            "search"
        }
    } else {
        if listing != "search" {
            args.push(
                if listing == "latest" {
                    "sort=latest-updated"
                } else {
                    "sort=most-viewed"
                }
                .to_string(),
            );
        } else {
            for (id, options) in OPTIONS {
                if matches!(*id, "genre[]" | "genres") {
                    let selected = selected_genres(f, options, id);
                    if *id == "genres" {
                        if !selected.is_empty() {
                            args.push(format!("genres={}", encode(&selected)));
                        }
                    } else {
                        args.extend(
                            selected
                                .split(',')
                                .filter(|s| !s.is_empty())
                                .map(|v| format!("genre%5B%5D={}", encode(v))),
                        );
                    }
                    continue;
                }
                if let Some((_, value)) = options.iter().find(|v| v.0 == field(f, id))
                    && !value.is_empty()
                {
                    args.push(format!("{}={}", encode(id), encode(value)));
                }
            }
            if SLUG == "jmanga" {
                args.extend(["status=all".into(), "language=all".into()]);
            }
            if LANG == "en" && !field(f, "sy").is_empty() {
                let year = field(f, "sy");
                if !year.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(INVALID.into());
                }
                args.push(format!("sy={year}"));
            }
        }
        "filter/"
    };
    args.push(format!("{}={n}", if LANG == "ja" { "p" } else { "page" }));
    let url = format!("{BASE}/{segment}?{}", args.join("&"));
    let doc = document(&url)?;
    let mut books = vec![];
    for a in doc.select(".manga_list-sbs .manga-poster")? {
        let img = first(&a, "img")?;
        books.push(BookItem {
            key: link(&url, &a.attr("href").ok_or(INVALID)?)?,
            title: img.attr("alt").ok_or(INVALID)?,
            author: None,
            cover_url: cover(&url, art(&img)),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("ul.pagination > li.active + li")?
            .is_some(),
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = document(key)?;
    let info = first(&doc, "#ani_detail")?;
    let mut author = None;
    let mut status = None;
    for item in info.select(".anisc-info > .item")? {
        match label(&item, ".item-head")?.as_deref() {
            Some("Authors:" | "著者:") => {
                let names = labels(&item, "a")?
                    .into_iter()
                    .map(|v| v.replace(',', "").trim().to_string())
                    .filter(|v| !v.is_empty())
                    .collect::<Vec<_>>();
                if !names.is_empty() {
                    author = Some(names.join(", "));
                }
            }
            Some("Status:" | "地位:") => status = label(&item, ".name")?,
            _ => (),
        }
    }
    let status = status.and_then(|s| match s.to_lowercase().as_str() {
        "ongoing" | "publishing" | "releasing" => Some("Ongoing".into()),
        "completed" | "finished" => Some("Completed".into()),
        "on-hold" | "on_hiatus" => Some("On hiatus".into()),
        "canceled" | "discontinued" => Some("Cancelled".into()),
        _ => None,
    });
    let title = first(&info, ".manga-name")?.text();
    let mut blocks = label(&info, ".description")?
        .into_iter()
        .collect::<Vec<_>>();
    blocks.extend(label(&info, ".manga-name-or")?.filter(|s| s != &title));
    if SLUG == "jmanga" {
        if let Some(views) = label(&doc, ".anisc-info .view")? {
            blocks.push(views);
        }
        if let Some(votes) = label(&doc, "[data-name=voted]")?
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|v| *v > 0)
            && let Some(score) = label(&doc, "[data-name=rating]")?
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| (0.0..=10.0).contains(v))
        {
            blocks.push(format!("{score}/10 ({votes})"));
        }
    }
    Ok(BookDetails {
        key: key.into(),
        title,
        author,
        status,
        description: (!blocks.is_empty()).then(|| blocks.join("\n\n")),
        genres: labels(&info, ".genres > a")?,
        cover_url: cover(key, info.select_first("img")?.and_then(|n| art(&n))),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let selector = if LANG == "ja" {
        "#ja-chaps > li.chapter-item"
    } else {
        "#en-chapters > li.chapter-item"
    };
    let doc = document(key)?;
    let names = series_names(
        label(&doc, "#ani_detail .manga-name")?,
        label(&doc, "#ani_detail .manga-name-or")?,
    );
    let mut rows = Vec::new();
    let mut identities = std::collections::BTreeMap::new();
    for node in doc.select(selector)?.iter().rev() {
        let Some(a) = node.select_first("a[href]")? else {
            continue;
        };
        let Some(raw) = a.attr("href") else { continue };
        let raw = raw.trim();
        if raw.is_empty()
            || raw.starts_with('#')
            || raw.to_ascii_lowercase().starts_with("javascript:")
        {
            continue;
        }
        let url = link(key, raw)?;
        if url.trim_end_matches('/') == key.trim_end_matches('/') {
            continue;
        }
        let id = node
            .attr("data-id")
            .filter(|s| !s.trim().is_empty())
            .map(|s| if LANG == "ja" { s.trim().to_owned() } else { s });
        if let Some(previous) = identities.insert(url.clone(), id.clone()) {
            if previous != id {
                return Err(INVALID.into());
            }
            continue;
        }
        if rows.len() >= 1600 {
            return Err(LIMIT.into());
        }
        let mut row = chapter(url, label(&a, ".name")?.unwrap_or_else(|| a.text()))?;
        row.series = names.clone();
        if let Some(id) = id {
            row.reader = Some(IndexedReader {
                id,
                pages: reader_images,
            });
        }
        rows.push(row);
    }
    Ok(rows)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    // Keep the durable chapter link; resolve the reader's current ID at selection.
    let id = first(&document(key)?, "div[data-reading-id]")?
        .attr("data-reading-id")
        .ok_or(INVALID)?;
    reader_images(key, if LANG == "ja" { id.trim() } else { &id })
}

fn reader_images(key: &str, id: &str) -> Reply<Vec<String>> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(INVALID.into());
    }
    let api = if LANG == "ja" {
        format!("{BASE}/json/chapter?mode=vertical&id={id}")
    } else {
        format!("{BASE}/ajax/image/list/{id}?mode=vertical")
    };
    let mut req = HostHttpRequest::get(api);
    req.headers.insert(
        "accept".into(),
        "application/json, text/javascript, */*; q=0.01".into(),
    );
    req.headers
        .insert("x-requested-with".into(), "XMLHttpRequest".into());
    let data: serde_json::Value =
        serde_json::from_str(&response(http::request(&req)?)?).map_err(|_| INVALID)?;
    if data["success"].as_bool() == Some(false) {
        return Err(DENIED.into());
    }
    let doc = Node::parse(data["html"].as_str().ok_or(INVALID)?)?;
    let selector = if SLUG == "manganow" {
        ".container-reader-chapter > .iv-card:not([data-url$='manganow.jpg'])"
    } else {
        ".container-reader-chapter > div > img"
    };
    doc.select(selector)?
        .iter()
        .map(|node| {
            let url = art(node)
                .or(node.select_first("img")?.and_then(|n| art(&n)))
                .ok_or(INVALID)?;
            absolute(key, &url)
        })
        .collect()
}
