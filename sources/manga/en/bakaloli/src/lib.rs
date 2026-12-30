//! Bakaloli read-only directory API. See NOTICE.
use mihon_illustrated::*;
use serde_json::{Value, json};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.bakaloli",
    name: "Bakaloli",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &["https://bakaloli.eu"],
    description: "Bakaloli public directory, chapter folders and numbered image files.",
};
fn href(v: &Value) -> ResultOf<&str> {
    v["href"].as_str().ok_or_else(|| INVALID.into())
}
fn list(path: &str) -> ResultOf<Vec<Value>> {
    if path != "/" {
        SITE.image(path)?;
    }
    let payload = json!({"action":"get","items":{"href":path,"what":1}});
    let mut response: Value = serde_json::from_str(&json_lookup(&SITE, "/", &payload.to_string())?)
        .map_err(|_| INVALID)?;
    let items = response["items"].as_array_mut().ok_or(INVALID)?;
    if items.first().and_then(|v| v["href"].as_str()) != Some(path) {
        return Err(DENIED.into());
    }
    Ok(std::mem::take(items))
}
fn child<'a>(parent: &str, row: &'a Value) -> ResultOf<&'a str> {
    let s = href(row)?
        .strip_prefix(parent)
        .ok_or(DENIED)?
        .trim_end_matches('/');
    safe_path(s)?;
    if s.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    Ok(s)
}
fn num(s: &str) -> Option<f32> {
    let v = s.trim_start_matches(|c: char| !c.is_ascii_digit());
    let mut len = v.bytes().take_while(u8::is_ascii_digit).count();
    if let Some(rest) = v[len..].strip_prefix('.') {
        len += 1 + rest.bytes().take_while(u8::is_ascii_digit).count();
    }
    v[..len].parse::<f32>().ok().filter(|n| n.is_finite())
}
fn authors(v: &Value) -> Option<String> {
    if let Some(name) = v.as_str() {
        return Some(name.into());
    }
    let names = v
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    (!names.is_empty()).then(|| names.join(", "))
}
fn item(row: &Value) -> ResultOf<BookItem> {
    let key = child("/", row)?;
    Ok(BookItem {
        key: key.into(),
        title: links::decode(key, false)?,
        author: authors(&row["tags"]["author"]).or_else(|| authors(&row["tags"]["artist"])),
        cover_url: row["thumbSquare"].as_str().and_then(|s| SITE.image(s).ok()),
    })
}
fn folder(key: &str) -> ResultOf<Vec<Value>> {
    let path = format!("/{key}/");
    if !list("/")?
        .iter()
        .skip(1)
        .any(|r| r["href"].as_str() == Some(path.as_str()))
    {
        return Err(DENIED.into());
    }
    if key.contains(['/', ':', '?']) {
        return Err(DENIED.into());
    }
    list(&path)
}
fn chapters(key: &str, items: &[Value]) -> ResultOf<Vec<ChapterItem>> {
    let mut out = vec![];
    for row in items.iter().skip(1) {
        if !href(row)?.ends_with('/') {
            continue;
        }
        let suffix = child(&format!("/{key}/"), row)?;
        let title = links::decode(suffix, false)?;
        out.push(ChapterItem {
            key: chapter_key(key, &format!("folder/{suffix}")),
            number: num(&title),
            title,
            date_upload: row["time"].as_i64(),
        });
    }
    if out.is_empty() {
        out.push(ChapterItem {
            key: chapter_key(key, "single"),
            number: Some(1.),
            title: "Oneshot".into(),
            date_upload: items[0]["time"].as_i64(),
        });
    }
    out.sort_by(|a, b| a.number.unwrap_or(-1.).total_cmp(&b.number.unwrap_or(-1.)));
    Ok(out)
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, list_id: &str, q: &str, _: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let mut rows = list("/")?;
        let entries = &mut rows[1..];
        if list_id == "latest" {
            entries.sort_by_key(|v| std::cmp::Reverse(v["lastModified"].as_i64()));
        }
        let direct = q
            .strip_prefix("https://bakaloli.eu/")
            .and_then(|v| v.split('/').next());
        let mut books = vec![];
        for v in entries {
            if !href(v)?.ends_with('/') {
                continue;
            }
            let b = item(v)?;
            if direct == Some(b.key.as_str()) || b.title.to_lowercase().contains(&q.to_lowercase())
            {
                books.push(b);
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let rows = folder(key)?;
        let b = item(&rows[0])?;
        let tags = &rows[0]["tags"];
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            author: b.author,
            cover_url: b.cover_url,
            status: tags["status"].as_str().map(String::from),
            genres: tags["type"]
                .as_str()
                .map(String::from)
                .into_iter()
                .collect(),
            description: tags["description"].as_str().map(String::from),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        chapters(key, &folder(key)?)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let mut rows = folder(key)?;
        if !chapters(key, &rows)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let mut parent = format!("/{key}/");
        if let Some(ch) = part.strip_prefix(&chapter_key(key, "folder/")) {
            parent.push_str(&format!("{ch}/"));
            rows = list(&parent)?;
        }
        let mut files = vec![];
        for row in rows.iter().skip(1) {
            let path = href(row)?;
            if path.ends_with('/') {
                continue;
            }
            let name = links::decode(child(&parent, row)?, false)?;
            if !matches!(
                name.to_lowercase().rsplit('.').next(),
                Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "avif")
            ) {
                continue;
            }
            files.push((num(&name).unwrap_or(-1.), name, SITE.image(path)?));
        }
        files.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        Ok(files.into_iter().map(|v| v.2).collect())
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
