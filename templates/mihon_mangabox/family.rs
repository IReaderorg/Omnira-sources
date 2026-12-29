// SPDX-License-Identifier: Apache-2.0
// Keiyoushi MangaBox.kt. Only the registered primary mirror is requested.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("genres.rs");
include!("../mihon_mangathemesia/genre_choices.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/labels.rs");
include!("../mihon_mangathemesia/attr.rs");
include!("../mihon_mangathemesia/images.rs");
include!("../mihon_mangathemesia/controls.rs");

fn legacy() -> bool {
    LEGACY
        && omnira_source_sdk::host::settings::get("pref_force_modern_layout").as_deref()
            != Some("true")
}

fn manga_slug(key: &str) -> Reply<&str> {
    let route = path(key)?.trim_end_matches('/');
    let slug = route.strip_prefix("manga/").unwrap_or(route);
    if slug.is_empty() || slug.contains('/') {
        return Err(DENIED.into());
    }
    Ok(slug)
}

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![
        choice(
            "sort",
            "Order",
            if legacy() {
                &["latest", "newest", "topview"]
            } else {
                &[
                    "latest", "newest", "views", "az", "chapters", "follows", "rating",
                ]
            },
        ),
        choice("status", "Status", &["all", "completed", "ongoing"]),
    ];
    genre_fields(&mut defs, GENRES, "genre", "Category", 1);
    defs
}

fn canonical(slug: &str, title: &str) -> String {
    let short = slug.as_bytes();
    if SLUG == "mangakakalot"
        && short.len() > 2
        && short[..2].iter().all(u8::is_ascii_lowercase)
        && short[2..].iter().all(u8::is_ascii_digit)
    {
        let clean: String = title
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace() || *c == '-')
            .collect();
        return clean
            .split(|c: char| c.is_whitespace() || c == '-')
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("-");
    }
    slug.into()
}

fn normalize(q: &str) -> String {
    q.to_lowercase()
        .chars()
        .map(|c| match c {
            'đ' => 'd',
            'à' | 'á' | 'ạ' | 'ả' | 'â' | 'ã' | 'ä' | 'å' | 'ă' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ'
            | 'ằ' | 'ắ' | 'ặ' | 'ẳ' | 'ẵ' => 'a',
            'è' | 'é' | 'ê' | 'ë' | 'ẹ' | 'ẻ' | 'ẽ' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => {
                'e'
            }
            'ì' | 'í' | 'î' | 'ï' | 'ị' | 'ỉ' | 'ĩ' => 'i',
            'ò' | 'ó' | 'ọ' | 'ỏ' | 'ô' | 'õ' | 'ö' | 'ơ' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ờ'
            | 'ớ' | 'ợ' | 'ở' | 'ỡ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'ư' | 'ụ' | 'ủ' | 'ũ' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => {
                'u'
            }
            'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
            _ if c.is_alphanumeric() => c,
            _ => '_',
        })
        .collect::<String>()
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

fn route(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> String {
    let sort = field(f, "sort");
    let status = field(f, "status");
    let selection = selected_genres(f, GENRES, "genre");
    let genre = selection.as_str();
    if listing == "popular" {
        return format!("{BASE}/manga-list/hot-manga?page={n}");
    }
    if listing == "latest" {
        return format!("{BASE}/manga-list/latest-manga?page={n}");
    }
    if !q.is_empty() {
        return if legacy() {
            format!("{BASE}/search/story/{}?page={n}", encode(&normalize(q)))
        } else {
            format!("{BASE}/search?q={}&page={n}", encode(q))
        };
    }
    if legacy() {
        let id = match sort {
            "newest" => 1,
            "topview" => 7,
            _ => 4,
        } + match status {
            "completed" => 1,
            "ongoing" => 2,
            _ => 0,
        };
        return format!(
            "{BASE}/genre/{}?filter={id}&page={n}",
            if genre.is_empty() {
                "all".into()
            } else {
                encode(genre)
            }
        );
    }
    let mut args = vec![];
    if !matches!(status, "" | "all") {
        args.push(format!("status={}", encode(status)));
    }
    if !matches!(genre, "" | "all") {
        args.push(format!("genres={}", encode(genre)));
    }
    if args.is_empty() && matches!(sort, "" | "latest") {
        return format!("{BASE}/manga-list/latest-manga?page={n}");
    }
    if !sort.is_empty() {
        args.push(format!("sort={}", encode(sort)));
    }
    args.push(format!("page={n}"));
    format!("{BASE}/search?{}", args.join("&"))
}

pub fn browse(listing: &str, q: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let url = route(listing, q, n, f);
    let doc = document(&url)?;
    let (selector, next) = match (legacy(), listing) {
        (true, "search") => (
            ".panel_story_list .story_item, div.list-truyen-item-wrap, div.list-comic-item-wrap",
            ".page_select + a[href]:not(.page_last), a.page-select + a:not(.page-last)",
        ),
        (true, _) => (
            "div.truyen-list > div.list-truyen-item-wrap, div.comic-list > .list-comic-item-wrap",
            "div.group_page, div.group-page a:not([href]) + a",
        ),
        _ => (
            "div.grid > div.group",
            "nav[aria-label=Pagination] a[aria-label*=Next]",
        ),
    };
    let mut books = vec![];
    for row in doc.select(selector)? {
        if legacy() && listing != "search" && row.select_first("a[data-id]")?.is_none() {
            continue;
        }
        let a = first(&row, "h3 a")?;
        let href = link(&url, &a.attr("href").ok_or(INVALID)?)?;
        let slug = path(&href)?
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .ok_or(INVALID)?;
        let title = a.text();
        let slug = canonical(slug, &title);
        if slug.is_empty() {
            continue;
        }
        books.push(BookItem {
            key: format!("{BASE}/manga/{slug}"),
            title,
            author: None,
            cover_url: cover(&url, row.select_first("img")?.and_then(|n| n.attr("src"))),
        });
    }
    let has_next_page = doc.select(next)?.iter().any(|a| !a.text().contains("Last"))
        || (!legacy()
            && labels(&doc, "nav[aria-label=Pagination] a")?
                .iter()
                .any(|s| s.contains("Next")));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = document(&format!("{BASE}/manga/{}", manga_slug(key)?))?;
    if doc.text().trim_start().starts_with("REDIRECT :") {
        return Err("source.removed".into());
    }
    let info = first(
        &doc,
        if legacy() {
            "div.manga-info-top, div.panel-story-info"
        } else {
            "div.relative.overflow-hidden:has(h1)"
        },
    )?;
    let mut author = None;
    let mut status = None;
    let mut genres = labels(&info, "a[href^='/genre/']")?;
    for row in info.select(if legacy() { "li, tr" } else { "aside span" })? {
        let text = row.text();
        let name = text.to_lowercase();
        let value = text
            .split_once(':')
            .map(|(_, s)| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        if name.starts_with("author") {
            author = value;
        } else if name.starts_with("status") {
            status = value;
        } else if name.starts_with("genres") {
            genres = labels(&row, "a")?;
        }
    }
    if legacy() {
        for row in info.select("tr")? {
            let headers = row.select("td")?;
            let [name, content, ..] = headers.as_slice() else {
                continue;
            };
            let label = name.text().to_lowercase();
            let value = content.text().trim().to_owned();
            if value.is_empty() {
                continue;
            }
            if label.contains("author") {
                author = Some(value);
            } else if label.contains("status") {
                status = Some(value);
            } else if label.contains("genres") {
                genres = labels(content, "a")?;
            }
        }
    } else {
        let mut writers = vec![];
        let mut previous = String::new();
        for span in info.select("aside span")? {
            let value = span.text().trim().to_owned();
            if previous.contains("Author") && !value.is_empty() {
                writers.push(value.clone());
            }
            if previous.contains("Status") && !value.is_empty() {
                status = Some(value.clone());
            }
            previous = value;
        }
        if !writers.is_empty() {
            author = Some(writers.join(", "));
        }
    }
    let status = status.and_then(|s| {
        if s.contains("Ongoing") {
            Some("Ongoing".into())
        } else if s.contains("Completed") {
            Some("Completed".into())
        } else {
            None
        }
    });
    let poster = if legacy() {
        "div.manga-info-pic img, span.info-image img"
    } else {
        "div.relative.overflow-hidden:has(h1) img"
    };
    let summary = if legacy() {
        "div#noidungm, div#panel-story-info-description, div#contentBox"
    } else {
        "div.prose-summary"
    };
    let title = first(&info, "h1, h2")?.text();
    let alternate = if legacy() {
        ".story-alternative, tr:has(.info-alternative) h2"
    } else {
        "div.relative.overflow-hidden:has(h1) h1 + p"
    };
    let mut description = label(&doc, summary)?;
    if let Some(raw) = label(&doc, alternate)? {
        let names = raw
            .strip_prefix("Alternative")
            .and_then(|s| s.trim_start().strip_prefix(':'))
            .unwrap_or(&raw)
            .trim();
        if !names.is_empty() && names != title && names.len() <= 1024 {
            let text = description.get_or_insert_with(String::new);
            if !text.is_empty() {
                text.push_str("\n\n");
            }
            text.push_str(names);
        }
    }
    Ok(BookDetails {
        key: key.into(),
        title,
        author,
        status,
        genres,
        description,
        cover_url: cover(key, doc.select_first(poster)?.and_then(|n| n.attr("src"))),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let slug = manga_slug(key)?;
    let data: serde_json::Value =
        serde_json::from_str(&get(&format!("{BASE}/api/manga/{slug}/chapters?limit=-1"))?)
            .map_err(|_| INVALID)?;
    if data["success"] != true {
        return Err(INVALID.into());
    }
    let mut rows = vec![];
    for c in data["data"]["chapters"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .rev()
    {
        let (Some(id), Some(name)) = (c["chapter_slug"].as_str(), c["chapter_name"].as_str())
        else {
            continue;
        };
        if id.contains(['/', ':', '?']) {
            return Err(INVALID.into());
        }
        let mut row = chapter(format!("{BASE}/manga/{slug}/{id}"), name.into())?;
        row.scanlator = BASE.strip_prefix("https://").map(str::to_owned);
        row.number = c["chapter_num"].as_f64().map(|v| v as f32);
        row.date_upload = c["updated_at"]
            .as_str()
            .and_then(|v| upload_date(v, None, false));
        rows.push(row);
    }
    Ok(rows)
}

fn array(html: &str, name: &str) -> Vec<String> {
    html.split(name)
        .skip(1)
        .filter_map(|s| s.trim_start().strip_prefix('='))
        .find_map(|s| {
            serde_json::Deserializer::from_str(s)
                .into_iter::<Vec<String>>()
                .next()?
                .ok()
        })
        .unwrap_or_default()
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let html = get(key)?;
    let doc = Node::parse(&html)?;
    if doc.select_first("div[data-page]")?.is_some() {
        return images(&doc, key, "div[data-page] > img", &["src"]);
    }
    let mut script = String::new();
    for node in doc.select("script")? {
        let body = node.outer_html();
        if body.contains("cdns") {
            script.push_str(&body);
            script.push('\n');
        }
    }
    let paths = array(&script, "chapterImages");
    if paths.len() > 512 {
        return Err(LIMIT.into());
    }
    if !paths.is_empty()
        && let Some(cdn) = array(&script, "cdns")
            .into_iter()
            .chain(array(&script, "backupImage"))
            .next()
    {
        let base = format!("{}/", cdn.trim_end_matches('/'));
        let host = origin(&base)?;
        return paths
            .iter()
            .map(|p| {
                let path = p.trim_matches('/');
                if path.is_empty() || path.contains("://") {
                    return Err(INVALID.into());
                }
                absolute(&base, &format!("{host}/{path}"))
            })
            .collect();
    }
    images(&doc, key, "div.container-chapter-reader > img", &["src"])
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let slug = manga_slug(url)?;
    let mut book = details(&format!("{BASE}/manga/{slug}"))?;
    let current = canonical(slug, &book.title);
    if current.is_empty() {
        return Err(INVALID.into());
    }
    book.key = format!("{BASE}/manga/{current}");
    Ok(book)
}
