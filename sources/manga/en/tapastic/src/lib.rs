//! Tapas public comics. No account state or private episodes. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use serde_json::Value;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.tapastic",
    name: "Tapas",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: true,
    latest: true,
    origins: &["https://tapas.io", "https://story-api.tapas.io"],
    description: "Tapas public comic catalog and free published episodes.",
};
fn json(s: &str) -> ResultOf<Value> {
    serde_json::from_str(s).map_err(|_| INVALID.into())
}
fn info(key: &str) -> ResultOf<HostHttpResponse> {
    let n = key.parse::<u64>().map_err(|_| DENIED)?;
    response(&format!("{}/series/{n}/info", SITE.base()))
}
fn listing(list: &str, page: u32) -> ResultOf<BookPage> {
    let api = Site {
        origins: &SITE.origins[1..],
        ..SITE
    };
    let offset = page.checked_sub(1).ok_or(INVALID)?;
    let op = if list == "popular" {
        "ranking?category_type=COMIC&subtab_id=17&size=25"
    } else {
        "genre?category_type=COMIC&sort_option=NEWEST_EPISODE&subtab_id=17&pageSize=25"
    };
    let data = json(&ajax(
        &api,
        &format!("/cosmos/api/v1/landing/{op}&page={offset}"),
    )?)?;
    let mut books = vec![];
    for row in data["data"]["items"].as_array().ok_or(INVALID)? {
        let cover_url = row["assetProperty"]["bookCoverImage"]
            .as_object()
            .and_then(|v| v.values().next())
            .and_then(Value::as_str)
            .and_then(|s| SITE.image(&format!("{s}.png")).ok());
        books.push(BookItem {
            key: row["seriesId"].as_u64().ok_or(INVALID)?.to_string(),
            title: row["title"].as_str().ok_or(INVALID)?.into(),
            author: None,
            cover_url,
        });
    }
    Ok(BookPage {
        books,
        has_next_page: data["meta"]["pagination"]["last"] == false,
    })
}
fn episode_index(key: &str) -> ResultOf<Vec<ChapterItem>> {
    let series = info(key)?;
    let since = time::origin_date(&series)?;
    let mut out = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for page in 1..=5 {
        let path = format!(
            "/series/{key}/episodes?page={page}&sort=NEWEST&since={since}&large=true&last_access=0"
        );
        let data = json(&ajax(&SITE, &path)?)?;
        let rows = &data["data"];
        for ch in rows["episodes"].as_array().ok_or(INVALID)? {
            if ch["free"] != true || ch["scheduled"] != false {
                continue;
            }
            let n = ch["id"].as_u64().ok_or(INVALID)?;
            if !seen.insert(n) {
                continue;
            }
            let date_upload = ch["publish_date"].as_str().and_then(time::timestamp);
            if date_upload.is_some_and(|d| d > since) {
                continue;
            }
            out.push(ChapterItem {
                key: chapter_key(key, &n.to_string()),
                title: ch["title"].as_str().ok_or(INVALID)?.into(),
                number: ch["scene"].as_f64().map(|v| v as f32),
                date_upload,
            });
        }
        if rows["pagination"]["has_next"] != true {
            out.reverse();
            return Ok(out);
        }
    }
    Err(LIMIT.into())
}
fn pages(key: &str, part: &str) -> ResultOf<Vec<(String, Option<String>)>> {
    if !episode_index(key)?.iter().any(|c| c.key == part) {
        return Err(DENIED.into());
    }
    let n = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
    let p = format!("episode/{n}");
    let doc = Node::parse(&get(&format!("{}/{p}", SITE.base()))?)?;
    if doc.select_first(".toolbar a[data-type='style']")?.is_some() {
        return Err(UNSUPPORTED.into());
    }
    let mut pages = vec![];
    for img in doc.select("img.content__img")? {
        let raw = img
            .attr("data-src")
            .or_else(|| img.attr("src"))
            .ok_or(INVALID)?;
        pages.push((links::absolute(&SITE, &p, &raw)?, None));
    }
    if pages.is_empty() {
        return Err("source.subscription".into());
    }
    Ok(pages)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, list: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if list != "search" {
            return listing(list, page);
        }
        if let Some(tail) = q.strip_prefix("https://tapas.io/series/") {
            let slug = tail.split('/').next().ok_or(DENIED)?;
            safe_path(slug)?;
            if slug.contains(['?', ':']) {
                return Err(DENIED.into());
            }
            let key = if slug.parse::<u64>().is_ok() {
                slug.to_owned()
            } else {
                let doc = Node::parse(&get(&format!("{}/series/{slug}/info", SITE.base()))?)?;
                doc.select_first("meta[content^='tapastic://series']")?
                    .and_then(|n| n.attr("content"))
                    .and_then(|s| s.rsplit('/').next().map(String::from))
                    .ok_or(INVALID)?
            };
            let b = self.details(&key)?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        let d = Node::parse(&get(&format!(
            "{}/search?pageNumber={page}&q={}&t=COMICS",
            SITE.base(),
            enc(q)
        ))?)?;
        let mut books = vec![];
        for row in d.select(".search-item-wrap")? {
            let key = row
                .select_first(".item__thumb a, .title-section .title a")?
                .and_then(|n| n.attr("data-series-id"))
                .ok_or(INVALID)?;
            key.parse::<u64>().map_err(|_| INVALID)?;
            let title = row
                .select_first(".item__thumb img")?
                .and_then(|n| n.attr("alt"))
                .or(row
                    .select_first(".title-section .title a")?
                    .map(|n| n.text()))
                .ok_or(INVALID)?;
            let cover_url = row
                .select_first(".item__thumb img, .thumb-wrap img")?
                .and_then(|n| n.attr("src"))
                .and_then(|s| SITE.image(&s).ok());
            books.push(BookItem {
                key,
                title,
                cover_url,
                author: None,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: d
                .select_first("a[class*='paging__button--next']")?
                .is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = Node::parse(&info(key)?.body)?;
        let title = d
            .select_first(".info__right .title")?
            .ok_or(INVALID)?
            .text();
        let names = d
            .select(".creator-section .name")?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>();
        let desc = d
            .select(
                ".description__body,.stats > a[href^='/static-landing/genre?category='],.colophon",
            )?
            .iter()
            .map(|n| n.text())
            .collect::<Vec<_>>();
        let status = d
            .select_first(".schedule-ico:has(.sp-ico-updated-line-pwt) + .schedule-label")?
            .and_then(|n| {
                let value = n.text().to_lowercase();
                if value.contains("updates") {
                    Some("Ongoing".into())
                } else if value.contains("completed") {
                    Some("Completed".into())
                } else {
                    None
                }
            });
        Ok(BookDetails {
            key: key.into(),
            title,
            author: (!names.is_empty()).then(|| names.join(", ")),
            status,
            description: (!desc.is_empty()).then(|| desc.join("\n\n")),
            genres: d.select(".genre-btn")?.iter().map(|n| n.text()).collect(),
            cover_url: d
                .select_first(".thumb.js-thumbnail img")?
                .and_then(|n| n.attr("src"))
                .and_then(|s| SITE.image(&s).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        episode_index(key)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        Ok(pages(key, part)?.into_iter().map(|p| p.0).collect())
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
