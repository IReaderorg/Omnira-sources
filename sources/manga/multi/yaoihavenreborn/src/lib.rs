//! Yaoi Haven Reborn Vuetify lists and media. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.multi.yaoihavenreborn",
    name: "Yaoi Haven Reborn",
    lang: "multi",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: false,
    origins: &["https://yaoihavenreborn.com"],
    description: "Yaoi Haven Reborn language, color and tag search with gallery pages.",
};
const LANG: Select<'static> = Select {
    id: "language",
    label: "Language",
    options: &[
        ("All", ""),
        ("English", "ENG"),
        ("Japanese", "JPN"),
        ("Chinese", "CHI"),
        ("Korean", "KOR"),
        ("Spanish", "SPA"),
        ("French", "FRE"),
        ("German", "GER"),
        ("Portuguese", "POR"),
        ("Italian", "ITA"),
        ("Russian", "RUS"),
        ("No Language", "ZZZ"),
    ],
};
const TAGS: &[&str] = &[
    "multi", "en", "ja", "zh", "ko", "es", "fr", "de", "pt", "it", "ru", "zxx",
];
const COLOR: Select<'static> = Select {
    id: "color",
    label: "Color",
    options: &[
        ("All", ""),
        ("Color only", "1"),
        ("Black and white only", "0"),
    ],
};
const MATCH: Select<'static> = Select {
    id: "match",
    label: "Included tags",
    options: &[("All of them", "all"), ("Any of them", "any")],
};
fn entry(s: &str, key: &str) -> Option<String> {
    let tail = s.split_once(&format!("{key}: '"))?.1;
    let mut out = String::new();
    let mut chars = tail.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => return Some(out),
            '\\' => match chars.next()? {
                'u' => {
                    let mut n = 0;
                    for _ in 0..4 {
                        n = 16 * n + chars.next()?.to_digit(16)?;
                    }
                    out.push(char::from_u32(n)?);
                }
                v => out.push(v),
            },
            _ => out.push(c),
        }
    }
    None
}
fn count(s: &str, key: &str) -> ResultOf<u32> {
    s.split_once(&format!("{key}: "))
        .and_then(|v| v.1.split(',').next())
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| INVALID.into())
}
fn work(key: &str) -> ResultOf<Node> {
    let (lang, slug) = key.split_once('/').ok_or(DENIED)?;
    safe_path(slug)?;
    if !TAGS.contains(&lang) || slug.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    Node::parse(&get(&format!("{}/doujinshi/{slug}/", SITE.base()))?)
}
fn info(n: &Node, k: &str) -> ResultOf<Option<String>> {
    for row in n.select("v-row")? {
        let cells = row.select("v-col")?;
        if cells.first().is_some_and(|c| c.text() == k) {
            return Ok(cells.get(1).map(|n| n.text()).filter(|s| !s.is_empty()));
        }
    }
    Ok(None)
}
fn date(s: &str) -> Option<i64> {
    let utc = time::month_day_year(s)?;
    let mut it = s.split_whitespace();
    let month = it.next()?.get(..3)?;
    let day = it.next()?.trim_end_matches(',').parse::<u8>().ok()?;
    let year = it.next()?.parse::<u16>().ok()?;
    if year < 2007 {
        return None;
    }
    let sunday = |d: u8| -> Option<u8> {
        let t = time::timestamp(&format!("Day, {d} {month} {year} 00:00:00 GMT"))?;
        Some(d + (7 - (t.div_euclid(86400000) + 4).rem_euclid(7) as u8) % 7)
    };
    let daylight = match month {
        "Mar" => day > sunday(8)?,
        "Nov" => day <= sunday(1)?,
        "Apr" | "May" | "Jun" | "Jul" | "Aug" | "Sep" | "Oct" => true,
        _ => false,
    };
    Some(utc + if daylight { 14400000 } else { 18000000 })
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split('/').next().unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            LANG.definition(),
            COLOR.definition(),
            MATCH.definition(),
            FilterDef::Text {
                id: "tags".into(),
                label: "Include tags".into(),
            },
            FilterDef::Text {
                id: "exclude".into(),
                label: "Exclude tags".into(),
            },
        ]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let mut params = vec![];
        if page > 1 {
            params.push(format!("page={page}"));
        }
        let mut code = "";
        if let Some(url) = q
            .strip_prefix("https://yaoihavenreborn.com/doujinshi/")
            .or_else(|| q.strip_prefix("https://www.yaoihavenreborn.com/doujinshi/"))
        {
            if !url.is_empty() && !url.starts_with('?') {
                let b = self.details(&format!("multi/{}", url.trim_end_matches('/')))?;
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
            for arg in url.trim_start_matches('?').split('&') {
                if let Some((k, v)) = arg.split_once('=')
                    && matches!(
                        k,
                        "language" | "name" | "color" | "tagsearchtype" | "tags" | "exclude"
                    )
                {
                    params.push(format!("{k}={}", enc(&links::decode(v, true)?)));
                }
            }
        } else if list == "search" {
            if !q.is_empty() {
                params.push(format!("name={}", enc(q)));
            }
            code = LANG.selected(f)?.unwrap_or("");
            for (name, v) in [
                ("language", code),
                ("color", COLOR.selected(f)?.unwrap_or("")),
                ("tagsearchtype", MATCH.selected(f)?.unwrap_or("all")),
            ] {
                if !v.is_empty() {
                    params.push(format!("{name}={v}"));
                }
            }
            for kind in ["tags", "exclude"] {
                if let Some(v) = f
                    .iter()
                    .find(|v| v.id == kind && !v.value.trim().is_empty())
                {
                    let raw = v
                        .value
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(",");
                    params.push(format!("{kind}={}", enc(&raw)));
                }
            }
        }
        let lang = TAGS[LANG
            .options
            .iter()
            .position(|v| v.1 == code)
            .ok_or(INVALID)?];
        let suffix = if params.is_empty() {
            String::new()
        } else {
            format!("?{}", params.join("&"))
        };
        let d = Node::parse(&get(&format!("{}/doujinshi/{suffix}", SITE.base()))?)?;
        let script = d
            .select("script")?
            .iter()
            .map(|n| n.outer_html())
            .find(|s| s.contains("doujinshi: ["))
            .ok_or(INVALID)?;
        let data = script
            .split_once("doujinshi: [")
            .and_then(|v| v.1.split_once("pages:"))
            .ok_or(INVALID)?
            .0;
        let mut books = vec![];
        for raw in data.split('{').skip(1) {
            let row = raw.split_once('}').ok_or(INVALID)?.0;
            let slug = entry(row, "slug").ok_or(INVALID)?;
            safe_path(&slug)?;
            if slug.contains([':', '/', '?']) {
                return Err(DENIED.into());
            }
            books.push(BookItem {
                key: format!("{lang}/{slug}"),
                title: entry(row, "name").ok_or(INVALID)?,
                author: entry(row, "artist"),
                cover_url: entry(row, "coverImage")
                    .and_then(|v| links::absolute(&SITE, "", &v).ok()),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: count(&script, "page")? < count(&script, "pages")?,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = work(key)?;
        let mut lines = vec![];
        for label in ["Language:", "Image Count:"] {
            if let Some(value) = info(&d, label)? {
                lines.push(format!("{label} {value}"));
            }
        }
        Ok(BookDetails {
            key: key.into(),
            title: d.select_first("h1.text-h5")?.ok_or(INVALID)?.text(),
            author: info(&d, "Artist:")?,
            genres: d
                .select("v-chip[href*='tags=']")?
                .iter()
                .map(|n| n.text())
                .collect(),
            description: (!lines.is_empty()).then(|| lines.join("\n")),
            cover_url: d
                .select_first("v-img[src^='/media/doujinshi/']")?
                .and_then(|n| n.attr("src"))
                .and_then(|s| SITE.image(&s).ok()),
            status: None,
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let date_upload = info(&work(key)?, "Updated:")?.and_then(|s| date(&s));
        Ok(vec![ChapterItem {
            key: chapter_key(key, "1"),
            title: "Chapter".into(),
            number: None,
            date_upload,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if part != chapter_key(key, "1") {
            return Err(DENIED.into());
        }
        work(key)?
            .select("v-img[src^='/media/doujinshi/']")?
            .iter()
            .map(|n| SITE.image(&n.attr("src").ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
