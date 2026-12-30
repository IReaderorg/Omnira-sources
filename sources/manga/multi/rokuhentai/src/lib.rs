//! RokuHentai cursor cards and reader paths. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use serde_json::Value;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.multi.rokuhentai",
    name: "RokuHentai",
    lang: "multi",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: false,
    origins: &["https://rokuhentai.com"],
    description: "RokuHentai cursor search and ordered image galleries.",
};
fn stamp(raw: &str) -> Option<i64> {
    let start = time::month_day_year(raw)?;
    let mut parts = raw.split_whitespace().skip(3);
    let (h, m) = parts.next()?.split_once(':')?;
    let mut hour = h.parse::<u8>().ok()?;
    let minute = m.parse::<u8>().ok()?;
    if hour == 0 || hour > 12 || minute >= 60 {
        return None;
    }
    hour %= 12;
    match parts.next()?.to_ascii_uppercase().as_str() {
        "PM" => hour += 12,
        "AM" => {}
        _ => return None,
    }
    Some(start + (i64::from(hour) * 60 + i64::from(minute)) * 60_000)
}
fn cover(n: &Node) -> Option<String> {
    let style = n.attr("style")?;
    let raw = style
        .strip_prefix("background-image: url(\"")?
        .strip_suffix("\");")?;
    SITE.image(raw).ok()
}
fn key_parts(key: &str) -> ResultOf<(&str, usize, Option<i64>, &str)> {
    let mut parts = key.split('|');
    let id = parts.next().ok_or(DENIED)?;
    safe_path(id)?;
    if id.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    let size = parts
        .next()
        .and_then(|v| v.parse::<usize>().ok())
        .ok_or(INVALID)?;
    let date = parts
        .next()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0);
    let mode = parts.next().ok_or(DENIED)?;
    if parts.next().is_some() || !matches!(mode, "pages" | "page-thumbnails") {
        return Err(DENIED.into());
    }
    Ok((id, size, date, mode))
}
fn card(n: &Node, mode: &str) -> ResultOf<BookItem> {
    let href = n.attr("href").ok_or(INVALID)?;
    let p = links::path(&SITE, "", href.split('#').next().ok_or(INVALID)?)?;
    let id = p.rsplit_once('/').ok_or(INVALID)?.0;
    let info = n
        .select_first(".mdc-typography--caption:last-child")?
        .ok_or(INVALID)?
        .text();
    let (size, raw) = info.split_once(" images ").ok_or(INVALID)?;
    let key = format!("{id}|{size}|{}|{mode}", stamp(raw).unwrap_or(0));
    key_parts(&key)?;
    Ok(BookItem {
        key,
        title: n
            .select_first(".site-manga-card__title--primary")?
            .ok_or(INVALID)?
            .text(),
        cover_url: n.select_first(".mdc-card__media")?.and_then(|n| cover(&n)),
        author: None,
    })
}
fn cards(body: &str, mode: &str) -> ResultOf<Vec<BookItem>> {
    if body.trim_start().starts_with('{') {
        let v: Value = serde_json::from_str(body).map_err(|_| INVALID)?;
        let mut out = vec![];
        for row in v["manga-cards"].as_array().ok_or(INVALID)? {
            let node = Node::parse(row.as_str().ok_or(INVALID)?)?
                .select_first(".site-popunder-ad-slot")?
                .ok_or(INVALID)?;
            out.push(card(&node, mode)?);
        }
        Ok(out)
    } else {
        Node::parse(body)?
            .select(".mdc-card > .site-popunder-ad-slot")?
            .iter()
            .map(|n| card(n, mode))
            .collect()
    }
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![FilterDef::Toggle {
            id: "thumb".into(),
            label: "Use thumbnail images".into(),
            default: false,
        }]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        if !(1..=6).contains(&page) {
            return Err(LIMIT.into());
        }
        let mode = if f.iter().any(|v| v.id == "thumb" && v.value == "true") {
            "page-thumbnails"
        } else {
            "pages"
        };
        let query = if list == "search" {
            format!("?q={}", enc(q))
        } else {
            String::new()
        };
        let mut books = cards(&get(&format!("{}/{query}", SITE.base()))?, mode)?;
        let mut cursors = std::collections::BTreeSet::new();
        for _ in 1..page {
            let Some(last) = books.last() else { break };
            let id = key_parts(&last.key)?.0;
            if !cursors.insert(id.to_owned()) {
                return Err(INVALID.into());
            }
            let sep = if query.is_empty() { "?" } else { "&" };
            books = cards(&ajax(&SITE, &format!("/_search{query}{sep}p={id}"))?, mode)?;
        }
        Ok(BookPage {
            has_next_page: !books.is_empty(),
            books,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (id, _, _, _) = key_parts(key)?;
        let d = Node::parse(&get(&format!("{}/{id}", SITE.base()))?)?;
        let names = d.select(".site-manga-info__info h6")?;
        let title = names.first().ok_or(INVALID)?.text();
        let mut author = None;
        let mut genres = vec![];
        for tag in d.select(".mdc-chip")? {
            let value = tag.text();
            let Some((k, v)) = value.split_once(": ") else {
                continue;
            };
            if k == "artist" {
                author = Some(v.to_owned());
            }
            genres.push(if v.contains(' ') {
                format!("{k}: \"{v}\"")
            } else {
                value
            });
        }
        Ok(BookDetails {
            key: key.into(),
            title,
            author,
            genres,
            description: names.get(1).map(|n| n.text()),
            cover_url: d
                .select_first(".site-manga-info .mdc-card__media")?
                .and_then(|n| cover(&n)),
            status: Some("Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (id, _, date_upload, _) = key_parts(key)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, id),
            title: self.details(key)?.title,
            number: Some(0.),
            date_upload,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (id, count, _, mode) = key_parts(key)?;
        if part != chapter_key(key, id) {
            return Err(DENIED.into());
        }
        if count > 512 {
            return Err(LIMIT.into());
        }
        self.details(key)?;
        (0..count)
            .map(|i| SITE.image(&format!("/_images/{mode}/{id}/{i}.jpg")))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
