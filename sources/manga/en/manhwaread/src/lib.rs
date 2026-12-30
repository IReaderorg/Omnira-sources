//! ManhwaRead. See NOTICE.
use mihon_encoded::{assigned, document, json, text64};
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use serde_json::Value;
static SITE: Site = Site {
    id: "org.omnira.en.manhwaread",
    name: "ManhwaRead",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: true,
    latest: true,
    origins: &["https://manhwaread.com", "https://manhwaread.org"],
    description: "ManhwaRead mirrors, search and chapters.",
};
const MIRROR: Select<'static> = Select {
    id: "mirror",
    label: "Mirror",
    options: &[("manhwaread.com", "com"), ("manhwaread.org", "org")],
};
const SORT: Select<'static> = Select {
    id: "sortby",
    label: "Sort by",
    options: &[
        ("Daily Views", "daily_top"),
        ("Release", "release"),
        ("New", "new"),
        ("A-Z", "alphabet"),
        ("Rating", "rating"),
        ("Bookmarks", "bookmarks"),
        ("Chapters", "chapters"),
        ("Comments", "comments"),
        ("Weekly Views", "weekly_top"),
        ("Monthly Views", "monthly_top"),
        ("Yearly Views", "yearly_top"),
        ("All Time Views", "all_top"),
    ],
};
const MODES: [Select<'static>; 3] = [
    Select {
        id: "keyword_mode",
        label: "Keyword mode",
        options: &[
            ("Contain", "contain"),
            ("Start With", "start-with"),
            ("End With", "end-with"),
        ],
    },
    Select {
        id: "s_mode",
        label: "Tags search mode",
        options: &[("AND", "AND"), ("OR", "OR")],
    },
    Select {
        id: "status",
        label: "Status",
        options: &[
            ("All Statuses", ""),
            ("Ongoing", "ongoing"),
            ("Completed", "completed"),
            ("Cancelled", "canceled"),
            ("Hiatus", "on-hold"),
            ("Incomplete", "incomplete"),
        ],
    },
];
const FIELDS: [(&str, &str); 8] = [
    ("artists[]", "Artist IDs"),
    ("authors[]", "Author IDs"),
    ("publishers[]", "Publisher IDs"),
    ("genres[]", "Genre IDs"),
    ("including[]", "Include tag IDs"),
    ("excluding[]", "Exclude tag IDs"),
    ("year_range", "Publish year range"),
    ("chapter_range", "Chapter range"),
];
#[derive(Default)]
struct Provider;
fn site(m: &str) -> ResultOf<Site> {
    let i = match m {
        "com" => 0,
        "org" => 1,
        _ => return Err(DENIED.into()),
    };
    Ok(Site {
        origins: &SITE.origins[i..i + 1],
        ..SITE
    })
}
fn series(key: &str) -> ResultOf<(Site, String, Node)> {
    let (m, slug) = key.split_once('/').ok_or(DENIED)?;
    safe_path(slug)?;
    if slug.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    let s = site(m)?;
    let p = format!("manhwa/{slug}/");
    let doc = document(&s, &p)?;
    Ok((s, p, doc))
}
fn date(raw: &str) -> Option<i64> {
    let mut parts = raw.split('/');
    let (d, m, y) = (parts.next()?, parts.next()?, parts.next()?);
    time::timestamp(&format!("{y}-{m}-{d}T00:00:00Z"))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut f = vec![
            MIRROR.definition(),
            SORT.definition(),
            FilterDef::Toggle {
                id: "asc".into(),
                label: "Ascending".into(),
                default: false,
            },
        ];
        f.extend(MODES.iter().map(|v| v.definition()));
        f.extend(FIELDS.iter().map(|(k, label)| FilterDef::Text {
            id: (*k).into(),
            label: (*label).into(),
        }));
        f
    }
    fn browse(&self, list: &str, q: &str, page: u32, fields: &[FilterValue]) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let m = MIRROR.selected(fields)?.unwrap_or("com");
        let s = site(m)?;
        let mut books = vec![];
        for (origin, which) in SITE.origins.iter().zip(["com", "org"]) {
            if let Some(path) = q.strip_prefix(&format!("{origin}/manhwa/")) {
                let b = self.details(&format!(
                    "{which}/{}",
                    path.split('/').next().ok_or(DENIED)?
                ))?;
                books.push(BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                });
                return Ok(BookPage {
                    books,
                    has_next_page: false,
                });
            }
        }
        let order = if list == "search" && fields.iter().any(|v| v.id == "asc" && v.value == "true")
        {
            "asc"
        } else {
            "desc"
        };
        let sort = match list {
            "popular" => "weekly_top",
            "latest" => "release",
            _ => SORT.selected(fields)?.unwrap_or("daily_top"),
        };
        let base = if page > 1 {
            format!("page/{page}/")
        } else {
            String::new()
        };
        let mut p = format!("{base}?s={}&sortby={sort}&order={order}", enc(q));
        if list == "search" {
            for f in &MODES {
                p.push_str(&format!(
                    "&{}={}",
                    f.id,
                    f.selected(fields)?.unwrap_or(f.options[0].1)
                ));
            }
            for (k, _) in FIELDS {
                if let Some(field) = fields.iter().find(|v| v.id == k) {
                    for v in field
                        .value
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        p.push_str(&format!("&{}={}", enc(k), enc(v)));
                    }
                }
            }
        }
        if p.len() > 4096 {
            return Err(LIMIT.into());
        }
        let d = document(&s, &p)?;
        for row in d.select(".main-container .manga-item")? {
            let a = row.select_first("a.manga-item__link")?.ok_or(INVALID)?;
            let path = links::path(&s, &p, &a.attr("href").ok_or(INVALID)?)?;
            let slug = path
                .strip_prefix("manhwa/")
                .ok_or(DENIED)?
                .trim_end_matches('/');
            if slug.contains('/') {
                return Err(DENIED.into());
            }
            books.push(BookItem {
                key: format!("{m}/{slug}"),
                title: a.text(),
                author: None,
                cover_url: row
                    .select_first(".manga-item__img img")?
                    .and_then(|n| links::absolute(&s, &p, &n.attr("src")?).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: d.select_first(".wp-pagenavi a.last")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (s, p, d) = series(key)?;
        let mut genres: Vec<_> = d
            .select("#mangaSummary .manga-genres a")?
            .iter()
            .map(|n| n.text())
            .collect();
        let mut authors = vec![];
        for (label, content) in d
            .select("#mangaSummary .text-primary")?
            .iter()
            .zip(d.select("#mangaSummary .text-primary + .flex")?)
        {
            let texts = content
                .select("a span:first-child")?
                .into_iter()
                .map(|n| n.text());
            match label.text().as_str() {
                "Author:" => authors.extend(texts),
                "Tags:" => genres.extend(texts),
                _ => {}
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: d
                .select_first("#mangaSummary .manga-titles h1")?
                .ok_or(INVALID)?
                .text(),
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            genres,
            status: d
                .select_first("#mangaSummary .manga-status")?
                .and_then(|n| n.attr("data-status")),
            description: d
                .select_first("#mangaDesc > .manga-desc__content")?
                .map(|n| n.text()),
            cover_url: d
                .select_first("head meta[property='og:image']")?
                .and_then(|n| links::absolute(&s, &p, &n.attr("content")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (s, p, d) = series(key)?;
        let mut chapters = vec![];
        for a in d.select("#chaptersList > a.chapter-item")? {
            let path = links::path(&s, &p, &a.attr("href").ok_or(INVALID)?)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, &path),
                title: a
                    .select_first("span.chapter-item__name")?
                    .ok_or(INVALID)?
                    .text(),
                date_upload: a
                    .select_first("span.chapter-item__date")?
                    .and_then(|n| date(&n.text())),
                number: None,
            });
        }
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let s = site(key.split_once('/').ok_or(DENIED)?.0)?;
        let raw = get(&format!(
            "{}/{}",
            s.base(),
            part.split_once("/chapter/").ok_or(DENIED)?.1
        ))?;
        let tail = assigned(&raw, "chapterData").ok_or(INVALID)?;
        let v = serde_json::Deserializer::from_str(&tail)
            .into_iter::<Value>()
            .next()
            .ok_or(INVALID)?
            .map_err(|_| INVALID)?;
        let base = v["base"].as_str().ok_or(INVALID)?;
        let data = json(&text64(v["data"].as_str().ok_or(INVALID)?)?)?;
        data.as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| s.image(&format!("{base}/{}", v["src"].as_str().ok_or(INVALID)?)))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
