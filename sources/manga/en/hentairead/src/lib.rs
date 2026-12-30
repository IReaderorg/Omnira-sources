//! HentaiRead English collection and single-chapter JSON. See NOTICE.
use mihon_encoded::{document, json, text64};
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.hentairead",
    name: "HentaiRead",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &["https://hentairead.com"],
    description: "HentaiRead English editions and collection chapters.",
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Latest", "new"),
        ("A-Z", "alphabet"),
        ("Rating", "rating"),
        ("Views", "views"),
    ],
};
const CATS: &[(&str, &str)] = &[
    ("Doujinshi", "4"),
    ("Manga", "52"),
    ("Artist CG", "4798"),
    ("Western", "36278"),
];
const TERMS: &[(&str, &str)] = &[
    ("manga_tag", "Tags"),
    ("artist", "Artists"),
    ("circle", "Circles"),
    ("character", "Characters"),
    ("collection", "Collections"),
    ("scanlator", "Scanlators"),
    ("convention", "Conventions"),
];
fn field<'a>(f: &'a [FilterValue], id: &str) -> Option<&'a str> {
    f.iter()
        .find(|v| v.id == id)
        .map(|v| v.value.trim())
        .filter(|s| !s.is_empty())
}
fn search(q: &str, p: u32, f: &[FilterValue]) -> ResultOf<String> {
    let mut url = format!("page/{p}?s={}&title-type=contains", enc(q));
    for &(_, id) in CATS {
        if field(f, id) != Some("false") {
            url.push_str(&format!("&categories%5B%5D={id}"));
        }
    }
    if let Some(raw) = field(f, "pages") {
        let n = raw
            .trim_start_matches(['>', '<', '='])
            .parse::<u32>()
            .map_err(|_| INVALID)?
            .clamp(1, 9999);
        let (min, max) = if raw.starts_with(">=") {
            (n, 9999)
        } else if raw.starts_with('>') {
            ((n + 1).min(9999), 9999)
        } else if raw.starts_with("<=") {
            (1, n)
        } else if raw.starts_with('<') {
            (1, n.saturating_sub(1).max(1))
        } else {
            (n, n)
        };
        url.push_str(&format!("&pages={min}-{max}"));
    }
    if let Some(raw) = field(f, "uploaded") {
        let mode = if raw.starts_with('>') {
            "after"
        } else if raw.starts_with('<') {
            "before"
        } else {
            "in"
        };
        let year = raw.chars().filter(char::is_ascii_digit).collect::<String>();
        url.push_str(&format!("&release-type={mode}&release={year}"));
    }
    let mut count = 0;
    for &(kind, _) in TERMS {
        let Some(raw) = field(f, kind) else { continue };
        for value in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            count += 1;
            if count > 6 {
                return Err(LIMIT.into());
            }
            let title = value.trim_start_matches('-');
            let tax = if kind == "artist" {
                "manga_artist"
            } else {
                kind
            };
            let lookup = format!(
                "/wp-admin/admin-ajax.php?action=search_manga_terms&search={}&taxonomy={tax}",
                enc(title)
            );
            let response = json(&ajax(&SITE, &lookup)?)?;
            let id = response["results"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .find(|v| {
                    v["text"]
                        .as_str()
                        .is_some_and(|s| s.to_lowercase() == title.to_lowercase())
                })
                .and_then(|v| v["id"].as_u64())
                .ok_or(INVALID)?;
            let param = if kind == "manga_tag" {
                if value.starts_with('-') {
                    "excluding".into()
                } else {
                    "including".into()
                }
            } else {
                format!("{kind}s")
            };
            url.push_str(&format!("&{param}%5B%5D={id}"));
        }
    }
    let dir = if field(f, "asc") == Some("true") {
        "asc"
    } else {
        "desc"
    };
    Ok(format!(
        "{url}&sortby={}&order={dir}",
        SORT.selected(f)?.unwrap_or("new")
    ))
}
fn slug(path: &str) -> ResultOf<&str> {
    let key = path
        .strip_prefix("hentai/")
        .and_then(|s| s.split('/').next())
        .ok_or(DENIED)?;
    safe_path(key)?;
    if key.contains(['?', ':']) {
        return Err(DENIED.into());
    }
    Ok(key)
}
fn doc(key: &str) -> ResultOf<Node> {
    safe_path(key)?;
    if key.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    document(&SITE, &format!("hentai/{key}/"))
}
fn names(d: &Node, kind: &str) -> ResultOf<Vec<String>> {
    Ok(
        d.select(&format!("a[href*='/{kind}/'] span:first-of-type"))?
            .iter()
            .map(|n| n.text())
            .collect(),
    )
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut out = vec![
            SORT.definition(),
            FilterDef::Toggle {
                id: "asc".into(),
                label: "Ascending".into(),
                default: false,
            },
            FilterDef::Text {
                id: "uploaded".into(),
                label: "Upload year".into(),
            },
            FilterDef::Text {
                id: "pages".into(),
                label: "Pages".into(),
            },
        ];
        for &(label, id) in CATS {
            out.push(FilterDef::Toggle {
                id: id.into(),
                label: label.into(),
                default: true,
            });
        }
        for &(id, label) in TERMS {
            out.push(FilterDef::Text {
                id: id.into(),
                label: label.into(),
            });
        }
        out
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if let Some(path) = q.strip_prefix("https://hentairead.com/") {
            let b = self.details(slug(path)?)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let p = if list == "search" {
            search(q, page, f)?
        } else {
            let tail = if page == 1 {
                String::new()
            } else {
                format!("page/{page}/")
            };
            format!(
                "hentai/{tail}?sortby={}",
                if list == "popular" { "views" } else { "new" }
            )
        };
        let d = document(&SITE, &p)?;
        let mut books = vec![];
        for row in d.select(".manga-item")? {
            let a = row.select_first("a.manga-item__link")?.ok_or(INVALID)?;
            let path = links::path(&SITE, &p, &a.attr("href").ok_or(INVALID)?)?;
            let cover_url = row
                .select_first("img")?
                .and_then(|n| {
                    ["data-src", "data-lazy-src", "srcset", "data-cfsrc", "src"]
                        .iter()
                        .find_map(|k| n.attr(k))
                })
                .and_then(|s| {
                    links::absolute(
                        &SITE,
                        &p,
                        s.split_whitespace().next()?.trim_end_matches(','),
                    )
                    .ok()
                });
            books.push(BookItem {
                key: slug(&path)?.into(),
                title: a.text(),
                author: None,
                cover_url,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: d.select_first("a[rel=next]")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = doc(key)?;
        let mut authors = names(&d, "circle")?;
        if authors.is_empty() {
            authors = names(&d, "artist")?;
        }
        let desc = d
            .select(".items-center")?
            .iter()
            .map(|n| n.text())
            .find(|s| s.contains("pages:"));
        Ok(BookDetails {
            key: key.into(),
            title: d.select_first("h1")?.ok_or(INVALID)?.text(),
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            genres: names(&d, "tag")?,
            status: None,
            description: desc,
            cover_url: d
                .select_first("meta[property='og:image']")?
                .and_then(|n| n.attr("content"))
                .and_then(|v| SITE.image(&v).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let d = doc(key)?;
        let mut out = vec![];
        if let Some(c) = d.select_first("div.collection-listing > div")? {
            for row in c.select("div.manga-item")? {
                let a = row.select_first("a.manga-item__link")?.ok_or(INVALID)?;
                let p = links::path(
                    &SITE,
                    &format!("hentai/{key}/"),
                    &a.attr("href").ok_or(INVALID)?,
                )?;
                let n = row
                    .select_first("div.collection-badge")?
                    .ok_or(INVALID)?
                    .text()
                    .parse::<f32>()
                    .map_err(|_| INVALID)?;
                if !n.is_finite() {
                    return Err(INVALID.into());
                }
                out.push(ChapterItem {
                    key: chapter_key(key, slug(&p)?),
                    title: format!("{n} - {}", a.text()),
                    number: Some(n),
                    date_upload: None,
                });
            }
            out.sort_by(|a, b| a.number.unwrap_or(0.).total_cmp(&b.number.unwrap_or(0.)));
        } else {
            let title = d
                .select_first("div.manga-titles h1")?
                .ok_or(INVALID)?
                .text();
            out.push(ChapterItem {
                key: chapter_key(key, key),
                title: format!("1 - {title}"),
                number: Some(1.),
                date_upload: None,
            });
        }
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let chapter = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        let d = document(&SITE, &format!("hentai/{chapter}/english/p/1/"))?;
        let script = d
            .select_first("#single-chapter-js-extra")?
            .ok_or(INVALID)?
            .outer_html();
        let raw = script
            .split_once("= ")
            .and_then(|v| v.1.split_once(';'))
            .ok_or(INVALID)?
            .0;
        let extra = json(raw)?;
        let base = extra["baseUrl"].as_str().ok_or(INVALID)?;
        let script = d
            .select_first("#single-chapter-js-before")?
            .ok_or(UNSUPPORTED)?
            .outer_html();
        let encoded = script
            .split(['\'', '"'])
            .find(|s| s.starts_with("ey") && s.len() > 8)
            .ok_or(INVALID)?;
        let data = json(&text64(encoded)?)?;
        data["data"]["chapter"]["images"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| {
                let s = v["src"].as_str().ok_or(INVALID)?;
                SITE.image(&format!("{base}/{s}"))
            })
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
