// SPDX-License-Identifier: Apache-2.0
// Keiyoushi FMReader.kt; only public documents and standard host sessions.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("../mihon_mangathemesia/dated_html.rs");
include!("genres.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use base64::Engine;

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let doc = document(url)?;
    let mut book = detail_document(url, &doc)?;
    if SLUG == "nihonkuni"
        && let Some(slug) = doc
            .select_first(".h0rating[slug]")?
            .and_then(|v| v.attr("slug"))
    {
        if slug.is_empty() || slug.contains(['/', '?', '#', ':']) {
            return Err(DENIED.into());
        }
        book.key = link(BASE, &format!("/manga-{slug}.html"))?;
    }
    Ok(book)
}

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![
        input("author", "Author"),
        input("group", "Group"),
        choice("m_status", "Status", &["All", "Ongoing", "Completed"]),
        choice("sort", "Order", &["views", "name", "last_update"]),
        FilterDef::Toggle {
            id: "asc".into(),
            label: "Ascending".into(),
            default: false,
        },
    ];
    tri_fields(&mut defs, GENRES);
    defs
}

fn route(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<String> {
    let base = format!("{BASE}/manga-list.html");
    if listing == "search" {
        let mut url = format!("{base}?name={}&page={n}", encode(q));
        let (included, excluded) = tri_genres(f, GENRES, "genre", "ungenre")?;
        let status = match field(f, "m_status") {
            "Completed" | "1" => "1",
            "Ongoing" | "2" => "2",
            "All" | "" => "",
            _ => return Err(INVALID.into()),
        };
        let sort = match field(f, "sort") {
            "" | "views" => "views",
            "name" => "name",
            "last_update" => "last_update",
            _ => return Err(INVALID.into()),
        };
        for (param, value) in [
            ("author", field(f, "author")),
            ("group", field(f, "group")),
            ("m_status", status),
            ("sort", sort),
            ("genre", included.as_str()),
            ("ungenre", excluded.as_str()),
        ] {
            url.push_str(&format!("&{param}={}", encode(value)));
        }
        if field(f, "asc") == "true" {
            url.push_str("&sort_type=ASC");
        }
        return Ok(url);
    }
    if listing == "latest" && SLUG == "welovemangaone" {
        return Ok(format!("{base}?page={n}&sort=last_update"));
    }
    let sort = if listing == "popular" {
        "views"
    } else {
        "last_update"
    };
    let fields = if SLUG == "nihonkuni" {
        "artist=&author=&group=&m_status=&name=&genre=&ungenre=&magazine=&"
    } else {
        ""
    };
    Ok(format!(
        "{base}?listType=pagination&page={n}&{fields}sort={sort}&sort_type=DESC"
    ))
}

fn photo(node: &Node) -> Option<String> {
    attr(
        node,
        &["data-original", "data-src", "data-bg", "data-srcset"],
    )
    .or_else(|| {
        node.attr("style").and_then(|s| {
            Some(
                s.split_once('(')?
                    .1
                    .split_once(')')?
                    .0
                    .trim_matches(['\'', '"'])
                    .to_owned(),
            )
        })
    })
    .or_else(|| node.attr("src"))
}

fn decode(s: &str) -> Reply<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(s.trim())
        .map_err(|_| INVALID)?;
    String::from_utf8(bytes).map_err(|_| INVALID.into())
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let url = route(listing, q, n, f)?;
    let doc = document(&url)?;
    let special = SLUG == "nihonkuni";
    let mut books = vec![];
    for row in doc.select(if special {
        "div.manga-grid div.manga-card"
    } else {
        "div.media, .thumb-item-flow"
    })? {
        let anchor = first(
            &row,
            if special {
                ".manga-title"
            } else {
                "h3 a, .series-title a"
            },
        )?;
        let selector = match SLUG {
            "rawlh" => "div.content.img-in-ratio",
            "nihonkuni" => ".manga-cover",
            _ => "img, .thumb-wrapper .img-in-ratio",
        };
        books.push(BookItem {
            key: link(&url, &anchor.attr("href").ok_or(INVALID)?)?,
            title: anchor.text(),
            author: None,
            cover_url: cover(&url, row.select_first(selector)?.as_ref().and_then(photo)),
        });
    }
    let next = if special {
        doc.select_first(".page-link.next[href]")?.is_some()
    } else {
        doc.select_first("div.col-lg-9 button.btn-info")?.is_some()
            || labels(&doc, ".pagination a:not(.disabled)")?
                .iter()
                .any(|v| v.contains('»'))
    };
    Ok(BookPage {
        books,
        has_next_page: next,
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    detail_document(key, &document(key)?)
}

fn detail_document(key: &str, doc: &Node) -> Reply<BookDetails> {
    let special = SLUG == "nihonkuni";
    let title = if special {
        match label(doc, ".breadcrumb-item.active")? {
            Some(title) => title,
            None => decode(
                &first(doc, "h1.manga-main-title")?
                    .attr("data-enc")
                    .ok_or(INVALID)?,
            )?,
        }
    } else {
        first(doc, ".manga-info h1, .manga-info h3")?.text()
    };
    let info = first(
        doc,
        match SLUG {
            "nihonkuni" => "div.manga-detail-container",
            "rawinu" => "div.card-body div.row",
            _ => "div.row",
        },
    )?;
    let poster = if special {
        "img.manga-cover-image"
    } else {
        "img.thumbnail"
    };
    let summary = if special {
        ".description-text-content"
    } else {
        "div.detail .content, div.row ~ div.row:has(h3:first-child) p, .summary-content p"
    };
    let writers = labels(&info, "li a.btn-info")?
        .into_iter()
        .filter(|s| !s.eq_ignore_ascii_case("Updating"))
        .collect::<Vec<_>>();
    let status = label(&info, "li a.btn-success")?.and_then(|s| match s.to_lowercase().as_str() {
        "completed" | "complete" | "đã hoàn thành" | "hoàn thành" | "tamamlandı" => {
            Some("Completed".into())
        }
        "ongoing" | "on going" | "updating" | "incomplete" | "chưa hoàn thành"
        | "đang cập nhật" | "đang tiến hành" | "devam ediyor" | "çevirisi yok" => {
            Some("Ongoing".into())
        }
        _ => None,
    });
    let alternate = if special {
        label(&info, "li:has(.fa-clone) .info-field-value")?
    } else {
        labels(&info, "li")?.into_iter().find_map(|v| {
            let (label, names) = v.split_once(':')?;
            (label.trim().eq_ignore_ascii_case("Other names")).then(|| names.trim().to_owned())
        })
    };
    let mut description = if special {
        if let Some(section) = doc.select_first(summary)? {
            let mut html = section.outer_html();
            for child in
                doc.select(".description-text-content > p, .description-text-content > div")?
            {
                html = html.replacen(&child.outer_html(), "", 1);
            }
            Some(Node::parse(&html)?.text())
        } else {
            None
        }
    } else {
        label(doc, summary)?
    };
    if let Some(names) = alternate.filter(|s| {
        !s.is_empty() && !s.to_lowercase().contains("updating") && *s != title && s.len() <= 1024
    }) {
        let text = description.get_or_insert_with(String::new);
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&names);
    }
    Ok(BookDetails {
        key: key.into(),
        title,
        author: (!writers.is_empty()).then(|| writers.join(", ")),
        status,
        genres: labels(
            &info,
            if special {
                "li:has(.fa-tags) a.btn-danger"
            } else {
                "li a.btn-danger"
            },
        )?,
        description,
        cover_url: cover(key, info.select_first(poster)?.as_ref().and_then(photo)),
    })
}

fn chapter_date(raw: &str, reference: Option<&str>) -> Option<i64> {
    let Some(reference) = reference else {
        return upload_date(raw, None, true);
    };
    let mut parts = raw.split_whitespace();
    let amount = parts.next()?.parse::<i64>().ok().filter(|n| *n >= 0);
    let word = parts
        .next()
        .unwrap_or("")
        .split('(')
        .next()?
        .trim_end_matches('s');
    let minutes = match word {
        "min" | "minute" | "phút" | "minuto" | "dakika" => 1,
        "hour" | "giờ" | "hora" | "saat" => 60,
        "day" | "ngày" | "día" | "gün" => 1440,
        "week" | "tuần" | "semana" | "hafta" => 10080,
        _ => return upload_date(raw, Some(reference), true),
    };
    let instant = utilities::dates(&[reference], None)
        .ok()?
        .into_iter()
        .next()
        .flatten()?;
    instant
        .div_euclid(60000)
        .checked_sub(amount?.checked_mul(minutes)?)?
        .checked_mul(60000)
}

fn manga_number(route: &str) -> Reply<&str> {
    for (end, _) in route.match_indices('/') {
        let part = &route[..end];
        let digits = part.len() - part.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        if (1..=32).contains(&digits) {
            return Ok(&part[end - digits..]);
        }
    }
    Err(INVALID.into())
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let api = format!("{BASE}/app/manga/controllers/cont.Listchapter.php");
    let (doc, reference) = match SLUG {
        "rawinu" => {
            let slug = path(key)?
                .strip_prefix("manga-")
                .and_then(|s| s.strip_suffix(".html"))
                .ok_or(INVALID)?;
            dated_document(&format!("{api}?slug={}", encode(slug)))?
        }
        "welovemangaone" => {
            let mid = manga_number(path(key)?)?;
            dated_document(&format!("{api}?mid={mid}"))?
        }
        _ => dated_document(key)?,
    };
    let selector = if SLUG == "nihonkuni" {
        "#chapters_raw_data > a"
    } else {
        "div#list-chapters p, table.table tr, .list-chapters > a"
    };
    let mut rows = vec![];
    let work = if SLUG == "nihonkuni" {
        label(&doc, ".breadcrumb-item.active")?
    } else {
        label(&doc, ".manga-info h1, .manga-info h3")?
    };
    let names = series_names(work.clone(), None);
    for row in doc.select(selector)?.into_iter().rev() {
        let anchor = if row.attr("href").is_some() {
            None
        } else {
            row.select_first("a")?
        };
        let a = anchor.as_ref().unwrap_or(&row);
        let Some(href) = a.attr("href") else { continue };
        let title = if SLUG == "nihonkuni" {
            first(&row, ".chapter-name")?.text()
        } else {
            attr(a, &["title"]).unwrap_or_else(|| a.text())
        };
        let title = if SLUG == "rawlh" {
            work.as_ref()
                .and_then(|v| title.strip_prefix(&format!("{v} ")))
                .unwrap_or(&title)
                .to_owned()
        } else {
            title
        };
        let base = if matches!(SLUG, "nihonkuni" | "rawinu") {
            BASE
        } else {
            key
        };
        if href.trim().is_empty() || href.trim().starts_with('#') {
            continue;
        }
        let mut c = chapter(link(base, &href)?, title)?;
        c.series = names.clone();
        c.date_upload = row
            .attr("data-time")
            .or(label(&row, "time, .chapter-time, .publishedDate")?)
            .and_then(|s| chapter_date(&s, reference.as_deref()));
        rows.push(c);
    }
    Ok(rows)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let mut doc = document(key)?;
    if SLUG == "nihonkuni" {
        return doc
            .select("img[id^=page]")?
            .iter()
            .filter(|n| n.attr("id").is_some_and(|v| v[4..].parse::<u32>().is_ok()))
            .map(|n| absolute(key, &n.attr("src").ok_or(INVALID)?))
            .collect();
    }
    if matches!(SLUG, "rawinu" | "welovemangaone") {
        let selector = if SLUG == "rawinu" {
            "input[name=chapter]#chapter"
        } else {
            "#chapter"
        };
        let id = first(&doc, selector)?
            .attr("value")
            .filter(|s| !s.trim().is_empty() && s.len() <= 128)
            .ok_or(INVALID)?;
        let script = if SLUG == "rawinu" {
            "cont.imagesChap.php"
        } else {
            "cont.listImg.php"
        };
        doc = document(&format!(
            "{BASE}/app/manga/controllers/{script}?cid={}",
            encode(&id)
        ))?;
    }
    doc.select("img.chapter-img")?
        .iter()
        .map(|img| {
            let url = if SLUG == "rawlh" {
                let data = attr(
                    img,
                    &[
                        "data-img",
                        "data-original",
                        "data-src",
                        "data-srcset",
                        "data-aload",
                        "src",
                    ],
                )
                .ok_or(INVALID)?;
                if data.contains('.') {
                    data
                } else {
                    decode(&data)?
                }
            } else {
                photo(img).ok_or(INVALID)?
            };
            absolute(key, &url)
        })
        .collect()
}

include!("../mihon_mangathemesia/tri_genres.rs");
