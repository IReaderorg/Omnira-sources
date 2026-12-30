//! LoLoBun free chapters. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use serde_json::Value;
static SITE: Site = Site {
    id: "org.omnira.en.lolobun",
    name: "LoLoBun",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: false,
    latest: false,
    origins: &["https://www.lolobun.com", "https://osrs.sfacg.com"],
    description: "LoLoBun comics and free chapters.",
};
#[derive(Default)]
struct Provider;
fn data(raw: &str) -> ResultOf<Value> {
    let mut row: Value = serde_json::from_str(raw).map_err(|_| INVALID)?;
    if row["data"].is_null() {
        return Err(DENIED.into());
    }
    Ok(row["data"].take())
}
fn id(s: &str) -> ResultOf<u32> {
    s.parse().map_err(|_| DENIED.into())
}
fn doc(key: &str) -> ResultOf<Node> {
    Node::parse(&get(&format!("{}/c/{}", SITE.base(), id(key)?))?)
}
fn date(s: &str) -> Option<i64> {
    let mut parts = s.split('/');
    let (m, d, y) = (parts.next()?, parts.next()?, parts.next()?);
    time::timestamp(&format!("{y}-{m}-{d}T00:00:00Z"))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, p: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        if p == 0 {
            return Err(INVALID.into());
        }
        let mut books = vec![];
        let mut has_next_page = false;
        if q.is_empty() {
            if p != 1 {
                return Err(UNSUPPORTED.into());
            }
            for row in Node::parse(&get(&format!("{}/", SITE.base()))?)?.select(".section-item")? {
                let Some(a) = row.select_first("a.name[href^='/c/']")? else {
                    continue;
                };
                let href = a.attr("href").ok_or(INVALID)?;
                let key = id(href
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .ok_or(INVALID)?)?
                .to_string();
                let cover_url = row
                    .select_first("img.cover")?
                    .and_then(|v| SITE.image(&v.attr("src")?).ok());
                books.push(BookItem {
                    key,
                    title: a.text(),
                    author: None,
                    cover_url,
                });
            }
        } else if let Some(raw) = q
            .strip_prefix("https://www.lolobun.com/c/")
            .or_else(|| q.strip_prefix("https://lolobun.com/c/"))
        {
            let b = self.details(raw.split('/').next().ok_or(DENIED)?)?;
            books.push(BookItem {
                key: b.key,
                title: b.title,
                author: b.author,
                cover_url: b.cover_url,
            });
        } else {
            let response = data(&get(&format!(
                "{}/ajax/Common.ashx?op=searchWorks&q={}&type=comic&pi={}",
                SITE.base(),
                enc(q),
                p - 1
            ))?)?;
            has_next_page = response["HasMore"].as_bool().ok_or(INVALID)?;
            for row in response["Items"].as_array().ok_or(INVALID)? {
                let cover_url = row["Cover"].as_str().and_then(|s| {
                    if s.starts_with("http") {
                        SITE.image(s).ok()
                    } else {
                        SITE.image(&format!("{}/web/comic/images/Logo/{s}", SITE.origins[1]))
                            .ok()
                    }
                });
                books.push(BookItem {
                    key: row["EntityId"].as_u64().ok_or(INVALID)?.to_string(),
                    title: row["Title"].as_str().ok_or(INVALID)?.into(),
                    author: None,
                    cover_url,
                });
            }
        }
        Ok(BookPage {
            books,
            has_next_page,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = doc(key)?;
        let info = d
            .select_first(".header-item-info .info")?
            .map(|v| v.text())
            .unwrap_or_default();
        let mut parts = info
            .split('·')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        Ok(BookDetails {
            key: key.into(),
            title: d
                .select_first(".header-item-info .name")?
                .ok_or(INVALID)?
                .text(),
            author: None,
            status: parts.next(),
            genres: parts.collect(),
            description: d.select_first("#comic-desc")?.map(|v| v.text()),
            cover_url: d
                .select_first("img.header-item-cover")?
                .and_then(|n| SITE.image(&n.attr("src")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let d = doc(key)?;
        let latest = d
            .select_first(".lastest-update-time")?
            .and_then(|v| date(&v.text()));
        let rows = d.select(".catalog-list .catalog-item")?;
        let mut out = vec![];
        let (mut last, mut extras) = (0_f32, 0_u32);
        for (i, row) in rows.iter().enumerate() {
            let link = row.select_first(".title a")?.ok_or(INVALID)?;
            let title = link.text();
            if let Some(n) = title
                .to_ascii_lowercase()
                .strip_prefix("chapter")
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
            {
                last = n;
                extras = 0;
            } else {
                extras += 1;
            }
            if row.select_first(".icon-box img[src*='lock']")?.is_some() {
                continue;
            }
            let href = links::path(
                &SITE,
                &format!("c/{key}"),
                &link.attr("href").ok_or(INVALID)?,
            )?;
            let part = href
                .strip_prefix(&format!("c/{key}/"))
                .ok_or(DENIED)?
                .trim_end_matches('/');
            safe_path(part)?;
            let date_upload = if i + 1 == rows.len() { latest } else { None };
            out.push(ChapterItem {
                key: chapter_key(key, part),
                title,
                number: Some(last + extras as f32 / 100.),
                date_upload,
            });
        }
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let chapter = part.rsplit('/').next().ok_or(DENIED)?;
        let list = data(&form_lookup(
            &SITE,
            "/ajax/comic.ashx?op=getChapterPic",
            &format!("chapId={}", enc(chapter)),
        )?)?;
        list.as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|s| SITE.image(s.as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
