//! Cathexis public Wix page map, fan index and chapters. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;
use serde_json::Value;
use std::collections::BTreeMap;
static SITE: Site = Site {
    id: "org.omnira.en.cathexis",
    name: "Cathexis",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: true,
    latest: false,
    origins: &["https://www.cathexis.world", "https://static.wixstatic.com"],
    description: "Cathexis comics and published Wix chapters.",
};
const COVER: &str = "https://static.wixstatic.com/media/b0c0d6_ee71b25cbc554d6596e29122c078d1a4~mv2_d_4302_6072_s_4_2.jpg/v1/fit/w_600,h_900,q_90/cover.jpg";
#[derive(Default)]
struct Provider;
fn document(path: &str) -> ResultOf<Node> {
    safe_path(path)?;
    if path.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}
fn titles(doc: &Node) -> ResultOf<BTreeMap<String, String>> {
    let s = doc
        .select_first("script#wix-viewer-model")?
        .ok_or(INVALID)?
        .outer_html();
    let raw = s
        .split_once('>')
        .and_then(|(_, v)| v.rsplit_once("</script>"))
        .ok_or(INVALID)?
        .0;
    let v: Value = serde_json::from_str(raw).map_err(|_| INVALID)?;
    let mut out = BTreeMap::new();
    for page in v["siteFeaturesConfigs"]["router"]["pagesMap"]
        .as_object()
        .ok_or(INVALID)?
        .values()
    {
        if let (Some(key), Some(name)) = (page["pageUriSEO"].as_str(), page["title"].as_str()) {
            out.insert(key.into(), name.trim().into());
        }
    }
    Ok(out)
}
fn media(img: Node) -> ResultOf<String> {
    let url = SITE.image(&img.attr("src").ok_or(INVALID)?)?;
    let file = url
        .strip_prefix("https://static.wixstatic.com/media/")
        .and_then(|s| s.split('/').next())
        .ok_or(DENIED)?;
    if file.is_empty() || file.contains('?') {
        return Err(DENIED.into());
    }
    SITE.image(&format!("https://static.wixstatic.com/media/{file}"))
}
fn index() -> ResultOf<Vec<(BookItem, String)>> {
    let doc = document("fan-comics")?;
    let map = titles(&doc)?;
    let main = BookItem {
        key: "sextherapy".into(),
        title: map.get("sextherapy").ok_or(INVALID)?.clone(),
        author: Some("Cathexis".into()),
        cover_url: Some(COVER.into()),
    };
    let mut out = vec![(main, String::new())];
    for row in doc.select(".wixui-repeater__item")? {
        let Some(a) = row.select_first("a.wixui-button[href]")? else {
            continue;
        };
        let key = links::path(&SITE, "fan-comics", &a.attr("href").ok_or(INVALID)?)?;
        let Some(title) = map.get(&key) else { continue };
        let cover_url = row.select_first("img")?.and_then(|img| media(img).ok());
        out.push((
            BookItem {
                key,
                title: title.clone(),
                author: Some("Cathexis".into()),
                cover_url,
            },
            a.text(),
        ));
    }
    Ok(out)
}
fn work(key: &str) -> ResultOf<BookItem> {
    index()?
        .into_iter()
        .map(|v| v.0)
        .find(|b| b.key == key)
        .ok_or_else(|| DENIED.into())
}
fn number(s: &str) -> Option<f32> {
    let v = s.trim_start_matches(|c: char| !c.is_ascii_digit());
    let digits = v.bytes().take_while(u8::is_ascii_digit).count();
    let decimals = v[digits..]
        .strip_prefix('.')
        .map_or(0, |d| 1 + d.bytes().take_while(u8::is_ascii_digit).count());
    v[..digits + decimals].parse().ok()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let search = q.trim().to_lowercase();
        let mut books = vec![];
        if page == 1 {
            let path = search
                .strip_prefix("https://www.cathexis.world/")
                .or_else(|| search.strip_prefix("https://cathexis.world/"))
                .and_then(|s| s.split('/').next());
            for (b, alias) in index()? {
                if path == Some(&b.key)
                    || b.title.to_lowercase().contains(&search)
                    || alias.to_lowercase().contains(&search)
                {
                    books.push(b);
                }
            }
            if books.is_empty()
                && let Some(p) = path
                && self
                    .chapters("sextherapy")?
                    .iter()
                    .any(|c| c.key == chapter_key("sextherapy", p))
            {
                books.push(work("sextherapy")?);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let b = work(key)?;
        let title = titles(&document(key)?)?.remove(key).ok_or(INVALID)?;
        Ok(BookDetails {
            key: b.key,
            title,
            cover_url: b.cover_url,
            author: b.author,
            status: Some("Ongoing".into()),
            description: None,
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        work(key)?;
        let mut out = vec![];
        for a in document(key)?.select(".wixui-repeater__item .wixui-button[href]")? {
            let path = links::path(&SITE, key, &a.attr("href").ok_or(INVALID)?)?;
            let title = a.text();
            out.push(ChapterItem {
                key: chapter_key(key, &path),
                number: number(&title),
                title,
                date_upload: None,
            });
        }
        if out.is_empty() {
            out.push(ChapterItem {
                key: chapter_key(key, key),
                number: None,
                title: "Chapter".into(),
                date_upload: None,
            });
        }
        out.sort_by(|a, b| a.number.unwrap_or(0.).total_cmp(&b.number.unwrap_or(0.)));
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let path = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        document(path)?
            .select("#PAGES_CONTAINER .wixui-image img")?
            .into_iter()
            .map(media)
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
