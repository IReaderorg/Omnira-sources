//! O Translations, Apache-2.0. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;
use serde_json::Value;
use std::collections::BTreeMap;

static SITE: Site = Site {
    id: "org.omnira.en.otranslations",
    name: "O Translations",
    lang: "en",
    origins: &["https://otl.moe"],
    nsfw: false,
    latest: true,
    direction: "rtl",
    kind: "manga",
    description: "O Translations trending series, search and illustrated chapters.",
};
#[derive(Default)]
struct Provider;
fn doc(path: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}
fn series(key: &str) -> ResultOf<Node> {
    safe_path(key)?;
    if key.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    doc(&format!("series/{key}/"))
}
fn json(s: &str) -> ResultOf<Value> {
    serde_json::from_str(s).map_err(|_| INVALID.into())
}
fn astro(mut v: &Value) -> ResultOf<&Value> {
    for _ in 0..16 {
        if !v[0].is_i64() {
            return Ok(v);
        }
        v = v.get(1).ok_or(INVALID)?;
    }
    Err(LIMIT.into())
}
fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
}
fn score(v: &Value, title: &str, w: &str) -> usize {
    let has = |k: &str| v[k].as_str().is_some_and(|s| s.to_lowercase().contains(w));
    let any = |k: &str| {
        v[k].as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|s| s.to_lowercase().contains(w))
    };
    if title == w {
        100
    } else if title.starts_with(w) {
        60
    } else if words(title).any(|s| s == w) {
        50
    } else if title.contains(w) {
        30
    } else if has("subtitle") {
        20
    } else if any("authors") || any("artists") {
        15
    } else if any("genres") || any("tags") || has("origin") {
        10
    } else {
        0
    }
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, listing: &str, q: &str, p: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let start = (p.checked_sub(1).ok_or(INVALID)? as usize)
            .checked_mul(100)
            .ok_or(LIMIT)?;
        let mut order = BTreeMap::new();
        if listing == "popular" {
            let trending = json(&get(&format!("{}/api/trending?window=today", SITE.base()))?)?;
            for (idx, v) in trending["series"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .enumerate()
            {
                order
                    .entry(v["series"].as_str().ok_or(INVALID)?.to_owned())
                    .or_insert(idx);
            }
        } else if listing == "latest" {
            for (idx, a) in doc("")?
                .select("[data-latest-item] a[href*='/series/']")?
                .into_iter()
                .enumerate()
            {
                let path = links::path(&SITE, "", &a.attr("href").ok_or(INVALID)?)?;
                let slug = path
                    .strip_prefix("series/")
                    .ok_or(INVALID)?
                    .split('/')
                    .next()
                    .ok_or(INVALID)?;
                order.entry(slug.to_owned()).or_insert(idx);
            }
        }
        let data = json(&get(&format!("{}/search-index.json", SITE.base()))?)?;
        let needle = q.to_lowercase();
        let terms: Vec<_> = words(&needle).collect();
        let mut list = vec![];
        for row in data.as_array().ok_or(INVALID)? {
            let title = row["title"].as_str().ok_or(INVALID)?;
            let key = row["slug"].as_str().ok_or(INVALID)?;
            let lower = title.to_lowercase();
            let mut total = 0;
            for w in &terms {
                let s = score(row, &lower, w);
                if s == 0 {
                    total = 0;
                    break;
                }
                total += s;
            }
            if !terms.is_empty() && total == 0 {
                continue;
            }
            list.push((
                order.get(key).copied().unwrap_or(usize::MAX),
                std::cmp::Reverse(total),
                BookItem {
                    key: key.into(),
                    title: title.into(),
                    author: row["authors"][0].as_str().map(String::from),
                    cover_url: row["cover"]
                        .as_str()
                        .and_then(|p| links::absolute(&SITE, "", p).ok()),
                },
            ));
        }
        if terms.is_empty() {
            list.sort_by_key(|v| v.0);
        } else {
            list.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.title.cmp(&b.2.title)));
        }
        let has_next_page = list.len().saturating_sub(start) > 100;
        Ok(BookPage {
            books: list
                .into_iter()
                .skip(start)
                .take(100)
                .map(|v| v.2)
                .collect(),
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = series(key)?;
        let mut genres = vec![];
        let mut fields = BTreeMap::new();
        for row in d.select("dl div")? {
            if let (Some(dt), Some(dd)) = (row.select_first("dt")?, row.select_first("dd")?) {
                if dt.text() == "Tags" {
                    genres.extend(dd.select("span")?.iter().map(|n| n.text()));
                }
                fields.insert(dt.text(), dd.text());
            }
        }
        genres.extend(fields.remove("Type"));
        genres.extend(d.select("main h1 ~ ul > li")?.iter().map(|n| n.text()));
        Ok(BookDetails {
            key: key.into(),
            title: d.select_first("main h1")?.ok_or(INVALID)?.text(),
            author: fields.remove("Authors"),
            status: fields.remove("Status"),
            genres,
            description: d.select_first("[data-synopsis]")?.map(|n| n.text()),
            cover_url: d.select_first("[data-cover-open] img")?.and_then(|n| {
                links::absolute(&SITE, &format!("series/{key}/"), &n.attr("src")?).ok()
            }),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut chapters = vec![];
        for li in series(key)?.select("li[data-chapter-number]")? {
            let n = li.attr("data-chapter-number").ok_or(INVALID)?;
            let label = li.attr("data-chapter-title").unwrap_or_default();
            let title = if label.is_empty() {
                format!("Chapter {n}")
            } else if label.starts_with("Chapter ") {
                label
            } else {
                format!("Chapter {n}: {label}")
            };
            let path = links::path(
                &SITE,
                &format!("series/{key}/"),
                &li.select_first("a[href]")?
                    .and_then(|v| v.attr("href"))
                    .ok_or(INVALID)?,
            )?;
            let id = path
                .strip_prefix("read/")
                .ok_or(DENIED)?
                .trim_end_matches('/');
            safe_path(id)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, id),
                title,
                number: n.parse().ok(),
                date_upload: None,
            });
        }
        chapters.reverse();
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let id = part.split_once("/chapter/").ok_or(DENIED)?.1;
        let props = doc(&format!("read/{id}/"))?
            .select_first("astro-island[component-url*='/Reader']")?
            .and_then(|n| n.attr("props"))
            .ok_or(INVALID)?;
        let v = json(&props)?;
        let chapter = astro(&astro(&v)?["chapter"])?;
        astro(&chapter["pages"])?
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|p| links::absolute(&SITE, "", astro(p)?.as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
