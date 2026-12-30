//! Voyce.Me GraphQL operations. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;
use serde_json::{Value, json};
static SITE: Site = Site {
    id: "org.omnira.en.voyceme",
    name: "Voyce.Me",
    lang: "en",
    kind: "manga",
    direction: "vertical",
    nsfw: false,
    latest: true,
    origins: &[
        "https://www.voyce.me",
        "https://hasura.voyce.me",
        "https://dlkfxmdtxtzpb.cloudfront.net",
    ],
    description: "Published Voyce.Me comics and ordered chapter images.",
};
const POPULAR: &str = r#"query($limit:Int,$offset:Int) {
  voyce_series(where:{publish:{_eq:1},type:{id:{_in:[2,4]}}},
    order_by:[{views_counts:{count:desc_nulls_last}}],limit:$limit,offset:$offset) { id slug thumbnail title }
}"#;
const LATEST: &str = r#"query($limit:Int,$offset:Int) {
  voyce_series(where:{publish:{_eq:1},type:{id:{_in:[2,4]}}},
    order_by:[{updated_at:desc}],limit:$limit,offset:$offset) { id slug thumbnail title }
}"#;
const SEARCH: &str = r#"query($searchTerm:String!,$limit:Int,$offset:Int) {
  voyce_series(where:{publish:{_eq:1},type:{id:{_in:[2,4]}},title:{_ilike:$searchTerm}},
    order_by:[{views_counts:{count:desc_nulls_last}}],limit:$limit,offset:$offset) { id slug thumbnail title }
}"#;
const SERIES: &str = r#"query($slug:String!) {
  voyce_series(where:{publish:{_eq:1},type:{id:{_in:[2,4]}},slug:{_eq:$slug}},limit:1) {
    id slug thumbnail title description status author { username }
    genres(order_by:[{genre:{title:asc}}]) { genre { title } }
    chapters(order_by:[{created_at:desc}]) { id title created_at }
  }
}"#;
const PAGES: &str = r#"query($chapterId:Int!) {
  voyce_chapter_images(where:{chapter_id:{_eq:$chapterId}},order_by:{sort_order:asc}) { image }
}"#;
#[derive(Default)]
struct Provider;
fn query(operation: &str, variables: Value) -> ResultOf<Value> {
    let api = Site {
        origins: &SITE.origins[1..2],
        ..SITE
    };
    let body = json!({"query":operation,"variables":variables}).to_string();
    let mut response: Value =
        serde_json::from_str(&json_lookup(&api, "/v1/graphql", &body)?).map_err(|_| INVALID)?;
    if response["errors"].as_array().is_some_and(|v| !v.is_empty()) {
        return Err(DENIED.into());
    }
    Ok(response["data"].take())
}
fn series(key: &str) -> ResultOf<Value> {
    safe_path(key)?;
    if key.contains(['?', ':', '/']) {
        return Err(DENIED.into());
    }
    let mut result = query(SERIES, json!({"slug":key}))?;
    let v = result["voyce_series"].get_mut(0).ok_or(DENIED)?.take();
    if v["slug"] != key {
        return Err(DENIED.into());
    }
    Ok(v)
}
fn media(path: &str) -> ResultOf<String> {
    safe_path(path)?;
    if path.starts_with('/') || path.contains(':') {
        return Err(DENIED.into());
    }
    SITE.image(&format!("{}/{path}", SITE.origins[2]))
}
fn item(v: &Value) -> ResultOf<BookItem> {
    Ok(BookItem {
        key: v["slug"].as_str().ok_or(INVALID)?.into(),
        title: v["title"].as_str().ok_or(INVALID)?.into(),
        cover_url: v["thumbnail"].as_str().and_then(|v| media(v).ok()),
        author: v["author"]["username"].as_str().map(String::from),
    })
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, list: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let offset = page
            .checked_sub(1)
            .and_then(|n| n.checked_mul(10))
            .filter(|n| *n <= i32::MAX as u32)
            .ok_or(INVALID)?;
        if let Some(p) = q.strip_prefix("https://www.voyce.me/series/") {
            let key = p.split('/').next().ok_or(DENIED)?;
            return Ok(BookPage {
                books: vec![item(&series(key)?)?],
                has_next_page: false,
            });
        }
        let mut args = json!({"limit":10,"offset":offset});
        let op = match list {
            "popular" => POPULAR,
            "latest" => LATEST,
            _ => {
                args["searchTerm"] = Value::String(format!("%{q}%"));
                SEARCH
            }
        };
        let data = query(op, args)?;
        let books = data["voyce_series"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(item)
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            has_next_page: books.len() == 10,
            books,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = series(key)?;
        let b = item(&row)?;
        let description = if let Some(raw) = row["description"].as_str() {
            let decoded = Node::parse(&format!("<textarea>{raw}</textarea>"))?
                .select_first("textarea")?
                .ok_or(INVALID)?
                .text();
            Some(Node::parse(&decoded)?.text())
        } else {
            None
        };
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            cover_url: b.cover_url,
            author: b.author,
            description,
            status: row["status"].as_str().map(String::from),
            genres: row["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v["genre"]["title"].as_str().map(String::from))
                .collect(),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let row = series(key)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut out = vec![];
        for ch in row["chapters"].as_array().ok_or(INVALID)? {
            let title = ch["title"].as_str().ok_or(INVALID)?;
            if !seen.insert(title) {
                continue;
            }
            let id = ch["id"].as_u64().ok_or(INVALID)?;
            let date_upload = ch["created_at"]
                .as_str()
                .and_then(|s| s.get(..10))
                .and_then(|v| time::timestamp(&format!("{v}T00:00:00Z")));
            out.push(ChapterItem {
                key: chapter_key(key, &id.to_string()),
                title: title.into(),
                number: None,
                date_upload,
            });
        }
        out.reverse();
        Ok(out)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|v| v.key == part) {
            return Err(DENIED.into());
        }
        let id = part
            .rsplit('/')
            .next()
            .ok_or(INVALID)?
            .parse::<u32>()
            .map_err(|_| INVALID)?;
        let data = query(PAGES, json!({"chapterId":id}))?;
        data["voyce_chapter_images"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|v| media(v["image"].as_str().ok_or(INVALID)?))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
