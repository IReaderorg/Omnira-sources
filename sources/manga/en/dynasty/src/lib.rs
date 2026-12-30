//! Dynasty Scans browse, tagging and chapter JSON. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
use std::collections::BTreeSet;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.dynasty",
    name: "Dynasty Scans",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &["https://dynasty-scans.com"],
    description: "Dynasty Scans series, chapters, anthologies, doujins and issues.",
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Smart", "_smart_"),
        ("Best Match", ""),
        ("Alphabetical", "name"),
        ("Date Added", "created_at"),
        ("Release Date", "released_on"),
    ],
};
const TYPES: &[(&str, &str)] = &[
    ("Series", "series"),
    ("Chapter", "chapters"),
    ("Anthology", "anthologies"),
    ("Doujin", "doujins"),
    ("Issue", "issues"),
];
const TAGS: &[(&str, &str)] = &[
    ("with", "Included tag IDs"),
    ("without", "Excluded tag IDs"),
    ("author", "Author"),
    ("scanlator", "Scanlator"),
    ("pairing", "Pairing"),
];
fn split(key: &str) -> ResultOf<(&str, &str)> {
    safe_path(key)?;
    let (dir, slug) = key.split_once('/').ok_or(DENIED)?;
    if !TYPES.iter().any(|v| v.1 == dir) || slug.is_empty() || slug.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok((dir, slug))
}
fn json(body: &str) -> ResultOf<Value> {
    serde_json::from_str(body).map_err(|_| INVALID.into())
}
fn read(key: &str, page: u64) -> ResultOf<Value> {
    let (_, slug) = split(key)?;
    let suffix = if page > 1 {
        format!("?page={page}")
    } else {
        String::new()
    };
    let data = json(&ajax(&SITE, &format!("/{key}.json{suffix}"))?)?;
    if data["permalink"] != slug {
        return Err(DENIED.into());
    }
    Ok(data)
}
fn public(v: &Value) -> bool {
    !v["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|t| t["name"] == "Licensed")
}
fn add(
    books: &mut Vec<BookItem>,
    seen: &mut BTreeSet<String>,
    key: String,
    title: &str,
) -> ResultOf<()> {
    let (dir, slug) = split(&key)?;
    let mut canonical = None;
    if dir == "chapters" {
        for marker in ["_ch", "_volume_"] {
            if let Some((before, rest)) = slug.split_once(marker)
                && !before.is_empty()
                && rest
                    .as_bytes()
                    .first()
                    .is_some_and(|b| b.is_ascii_digit() || *b == b'_')
            {
                canonical = Some(format!("series/{before}"));
                break;
            }
        }
    }
    let name = if title.is_empty() || canonical.is_some() {
        let s = canonical
            .as_deref()
            .and_then(|v| v.split_once('/'))
            .map_or(slug, |v| v.1);
        s.split('_')
            .map(|w| {
                let mut chars = w.chars();
                let head = chars
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_default();
                format!("{head}{}", chars.as_str())
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        title.to_owned()
    };
    let key = canonical.unwrap_or(key);
    if seen.insert(key.clone()) {
        books.push(BookItem {
            key,
            title: name,
            author: None,
            cover_url: None,
        });
    }
    Ok(())
}
fn latest(page: u32) -> ResultOf<BookPage> {
    let data = json(&ajax(&SITE, &format!("/chapters/added.json?page={page}"))?)?;
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for ch in data["chapters"].as_array().ok_or(INVALID)? {
        let mut has_series = false;
        for tag in ch["tags"].as_array().ok_or(INVALID)? {
            let Some(&(_, dir)) = TYPES
                .iter()
                .find(|(name, _)| tag["type"].as_str() == Some(*name))
            else {
                continue;
            };
            if dir == "chapters" {
                continue;
            }
            has_series |= dir == "series";
            let key = format!("{dir}/{}", tag["permalink"].as_str().ok_or(INVALID)?);
            split(&key)?;
            if seen.insert(key.clone()) {
                books.push(BookItem {
                    key,
                    title: tag["name"].as_str().ok_or(INVALID)?.into(),
                    author: None,
                    cover_url: None,
                });
            }
        }
        if !has_series {
            let key = format!("chapters/{}", ch["permalink"].as_str().ok_or(INVALID)?);
            split(&key)?;
            if seen.insert(key.clone()) {
                books.push(BookItem {
                    key,
                    title: ch["title"].as_str().ok_or(INVALID)?.into(),
                    author: None,
                    cover_url: None,
                });
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: data["current_page"].as_u64().ok_or(INVALID)?
            < data["total_pages"].as_u64().ok_or(INVALID)?,
    })
}
fn enabled(f: &[FilterValue], id: &str) -> bool {
    !f.iter().any(|v| v.id == id && v.value == "false")
}
fn search(q: &str, page: u32, f: &[FilterValue]) -> ResultOf<String> {
    let sort = match SORT.selected(f)?.unwrap_or("_smart_") {
        "_smart_" if q.is_empty() => "released_on",
        "_smart_" => "",
        v => v,
    };
    let mut url = format!("{}/search?q={}&sort={sort}", SITE.base(), enc(q));
    for &(name, dir) in TYPES {
        if enabled(f, dir) {
            url.push_str(&format!("&classes%5B%5D={name}"));
        }
    }
    if !enabled(f, "chapters") && (enabled(f, "series") || enabled(f, "doujins")) {
        url.push_str("&classes%5B%5D=Chapter");
    }
    let mut queries = 0;
    for &(id, label) in TAGS {
        let Some(field) = f.iter().find(|v| v.id == id) else {
            continue;
        };
        for item in field
            .value
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let tag = if matches!(id, "with" | "without") {
                item.parse::<u64>().map_err(|_| INVALID)?
            } else {
                queries += 1;
                if queries > 5 {
                    return Err(LIMIT.into());
                }
                let name = item.to_lowercase();
                let data = json(&form_lookup(
                    &SITE,
                    "/tags/suggest",
                    &format!("query={}", enc(&name)),
                )?)?;
                data.as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .find(|v| {
                        v["type"] == label
                            && v["name"]
                                .as_str()
                                .is_some_and(|s| s.trim().to_lowercase() == name)
                    })
                    .and_then(|v| v["id"].as_u64())
                    .ok_or(INVALID)?
            };
            let mode = if id == "without" { "without" } else { "with" };
            url.push_str(&format!("&{mode}%5B%5D={tag}"));
        }
    }
    Ok(format!("{url}&page={page}"))
}
fn date(v: &Value) -> Option<i64> {
    time::timestamp(&format!("{}T00:00:00Z", v["released_on"].as_str()?))
}
fn chapter_list(key: &str) -> ResultOf<Vec<ChapterItem>> {
    let (dir, slug) = split(key)?;
    let first = read(key, 1)?;
    if !public(&first) {
        return Err(DENIED.into());
    }
    if dir == "chapters" {
        return Ok(vec![ChapterItem {
            key: chapter_key(key, slug),
            title: "Chapter".into(),
            number: None,
            date_upload: date(&first),
        }]);
    }
    let pages = first["total_pages"].as_u64().unwrap_or(1).max(1);
    if pages > 5 {
        return Err(LIMIT.into());
    }
    let mut out = vec![];
    let mut header = None;
    for page in 1..=pages {
        let next;
        let page_data = if page == 1 {
            &first
        } else {
            next = read(key, page)?;
            &next
        };
        for ch in page_data["taggings"].as_array().ok_or(INVALID)? {
            if ch.get("header").is_some() {
                header = ch["header"].as_str().map(String::from);
                continue;
            }
            if !public(ch) {
                continue;
            }
            let slug = ch["permalink"].as_str().ok_or(INVALID)?;
            split(&format!("chapters/{slug}"))?;
            let mut title = ch["title"].as_str().ok_or(INVALID)?.to_owned();
            if let Some(h) = &header {
                title = format!("{h} {title}");
            }
            if dir != "series" {
                let authors = ch["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|t| t["type"] == "Author")
                    .filter_map(|t| t["name"].as_str())
                    .collect::<Vec<_>>();
                if !authors.is_empty() {
                    title.push_str(&format!(" by {}", authors.join(" and ")));
                }
            }
            out.push(ChapterItem {
                key: chapter_key(key, slug),
                title,
                number: None,
                date_upload: date(ch),
            });
        }
    }
    if dir == "doujins" {
        out.reverse();
    }
    Ok(out)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut f = vec![SORT.definition()];
        for &(label, id) in TYPES {
            f.push(FilterDef::Toggle {
                id: id.into(),
                label: label.into(),
                default: true,
            });
        }
        for &(id, label) in TAGS {
            f.push(FilterDef::Text {
                id: id.into(),
                label: label.into(),
            });
        }
        f
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if list == "latest" {
            return latest(page);
        }
        let mut books = vec![];
        let mut seen = BTreeSet::new();
        let q = q.trim();
        if let Some(key) = q.strip_prefix("https://dynasty-scans.com/") {
            add(
                &mut books,
                &mut seen,
                key.trim_end_matches('/').to_owned(),
                "",
            )?;
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let hot = list == "popular";
        let url = if hot {
            format!("{}/", SITE.base())
        } else {
            search(q, page, f)?
        };
        let doc = Node::parse(&get(&url)?)?;
        let anchors = if hot {
            let mut items = vec![];
            let mut active = false;
            for n in doc.select("h4,ul.cover-list")? {
                if n.outer_html().starts_with("<h4") {
                    active = n.text().contains("Most Popular of Past 7 Days");
                } else if active {
                    items.extend(n.select("a.thumbnail")?);
                    break;
                }
            }
            items
        } else {
            doc.select(
                ".chapter-list a.name[href],.chapter-list .doujin_tags a[href*='/doujins/']",
            )?
        };
        for a in anchors {
            let Some(href) = a.attr("href") else { continue };
            let Ok(path) = links::path(&SITE, "", href.split('#').next().ok_or(INVALID)?) else {
                continue;
            };
            let mut pieces = path.split('/');
            let (Some(dir), Some(slug)) = (pieces.next(), pieces.next()) else {
                continue;
            };
            let key = format!("{}/{slug}", if hot { "chapters" } else { dir });
            if split(&key).is_err() {
                continue;
            }
            let title = if hot { String::new() } else { a.text() };
            add(&mut books, &mut seen, key, &title)?;
        }
        if !hot {
            let first = books.first().map(|b| BookItem {
                key: b.key.clone(),
                title: b.title.clone(),
                author: None,
                cover_url: None,
            });
            books.retain(|b| b.key.split_once('/').is_some_and(|v| enabled(f, v.0)));
            if books.is_empty() {
                books.extend(first);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: !hot && doc.select_first(".pagination [rel=next]")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = read(key, 1)?;
        let single = key.starts_with("chapters/");
        let mut authors = vec![];
        let mut genres = vec![];
        let mut status = single.then(|| "Completed".to_owned());
        for row in std::iter::once(&data).chain(data["taggings"].as_array().into_iter().flatten()) {
            for t in row["tags"].as_array().into_iter().flatten() {
                let Some(n) = t["name"].as_str() else {
                    continue;
                };
                match t["type"].as_str() {
                    Some("Author") if !authors.contains(&n) => authors.push(n),
                    Some("General") if !genres.iter().any(|s| s == n) => genres.push(n.to_owned()),
                    _ if !single
                        && matches!(
                            n,
                            "Completed"
                                | "Ongoing"
                                | "On Hiatus"
                                | "Licensed"
                                | "Dropped"
                                | "Cancelled"
                        ) =>
                    {
                        status = Some(n.to_owned())
                    }
                    _ => {}
                }
            }
        }
        let cover = if single {
            data["pages"][0]["url"].as_str()
        } else {
            data["cover"].as_str()
        };
        let cover_url = cover.and_then(|v| {
            let file = v.trim_start_matches('/');
            if !single && !file.starts_with("system/") && !file.contains(':') {
                SITE.image(&format!("/system/tag_contents_covers/000/{file}"))
                    .ok()
            } else {
                links::absolute(&SITE, "", v).ok()
            }
        });
        let description = data["description"]
            .as_str()
            .map(Node::parse)
            .transpose()?
            .map(|n| n.text());
        Ok(BookDetails {
            key: key.into(),
            title: data[if single { "title" } else { "name" }]
                .as_str()
                .ok_or(INVALID)?
                .into(),
            author: (!authors.is_empty())
                .then(|| authors.into_iter().take(15).collect::<Vec<_>>().join(", ")),
            cover_url,
            description,
            status,
            genres,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        chapter_list(key)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let slug = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        if key.starts_with("chapters/") {
            if key != format!("chapters/{slug}") {
                return Err(DENIED.into());
            }
        } else if !chapter_list(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let v = read(&format!("chapters/{slug}"), 1)?;
        if !public(&v) {
            return Err(DENIED.into());
        }
        v["pages"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|p| links::absolute(&SITE, "", p["url"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
