//! Reinbach category stories, title-card boundaries and dated page posts. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
use serde_json::Value;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.reinbach",
    name: "Reinbach Art",
    lang: "en",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: false,
    origins: &["https://reinbachart.com"],
    description: "Reinbach stories and chapters grouped by publication date.",
};
const GENRES: &[&str] = &["Adult", "Comedy", "Romance", "School Life", "Slice of Life"];
fn api(path: &str) -> ResultOf<Value> {
    serde_json::from_str(&ajax(&SITE, &format!("/wp-json/wp/v2/{path}"))?)
        .map_err(|_| INVALID.into())
}
fn story(row: &Value) -> bool {
    let Some(name) = row["name"].as_str() else {
        return false;
    };
    row["parent"] == 0
        && row["count"].as_u64().unwrap_or(0) > 1
        && row["link"].as_str().is_some_and(|v| !v.is_empty())
        && !name.to_lowercase().contains("uncategor")
        && !name
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|s| s.eq_ignore_ascii_case("chapter"))
}
fn category(key: &str) -> ResultOf<Value> {
    let id = key.parse::<u64>().map_err(|_| DENIED)?;
    let row = api(&format!("categories/{id}"))?;
    if !story(&row) || row["id"] != id {
        return Err(DENIED.into());
    }
    Ok(row)
}
fn image(post: &Value) -> ResultOf<Option<String>> {
    let content = post["content"]["rendered"].as_str().ok_or(INVALID)?;
    let Some(img) = Node::parse(content)?.select_first("img")? else {
        return Ok(None);
    };
    img.attr("data-src")
        .or_else(|| img.attr("src"))
        .map(|s| SITE.image(&s))
        .transpose()
}
fn cover(key: &str) -> ResultOf<Option<String>> {
    let posts = api(&format!(
        "posts?categories={key}&per_page=1&orderby=date&order=asc&_fields=content"
    ))?;
    match posts.get(0) {
        Some(v) => image(v),
        None => Ok(None),
    }
}
fn title(v: &Value) -> ResultOf<String> {
    Ok(Node::parse(v.as_str().ok_or(INVALID)?)?.text())
}
fn marker(name: &str) -> bool {
    name.trim_start()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case("chapter"))
}
fn intro() -> ResultOf<Option<String>> {
    let data = api("pages?slug=characters&_fields=content")?;
    let Some(body) = data[0]["content"]["rendered"].as_str() else {
        return Ok(None);
    };
    let paragraphs = Node::parse(body)?
        .select("p")?
        .iter()
        .map(|n| n.text())
        .filter(|s| !s.trim().is_empty())
        .take_while(|s| !s.to_lowercase().starts_with("let"))
        .collect::<Vec<_>>();
    Ok((!paragraphs.is_empty()).then(|| paragraphs.join("\n\n")))
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, _: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let term = q.trim().to_lowercase();
        let direct = term
            .strip_prefix("https://reinbachart.com/category/")
            .and_then(|s| s.split('/').next());
        let data = if let Some(slug) = direct {
            api(&format!("categories?slug={}", enc(slug)))?
        } else {
            api(
                "categories?per_page=100&orderby=count&order=desc&_fields=id%2Cname%2Cslug%2Ccount%2Cparent%2Clink",
            )?
        };
        let mut books = vec![];
        for row in data.as_array().ok_or(INVALID)?.iter().filter(|v| story(v)) {
            let title = title(&row["name"])?;
            if direct.is_none()
                && !title.to_lowercase().contains(&term)
                && !GENRES.iter().any(|s| s.to_lowercase().contains(&term))
            {
                continue;
            }
            let key = row["id"].as_u64().ok_or(INVALID)?.to_string();
            let cover_url = if books.len() < 4 { cover(&key)? } else { None };
            books.push(BookItem {
                key,
                title,
                author: Some("Reinbach".into()),
                cover_url,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let data = category(key)?;
        let description = if data["slug"] == "this-romantic-world" {
            intro()?
        } else {
            None
        };
        Ok(BookDetails {
            key: key.into(),
            title: title(&data["name"])?,
            author: Some("Reinbach".into()),
            genres: GENRES.iter().map(|s| s.to_string()).collect(),
            description,
            cover_url: cover(key)?,
            status: Some("Ongoing".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        category(key)?;
        let rows = api(&format!(
            "posts?categories={key}&search=Chapter&per_page=100&orderby=date&order=asc&_fields=id%2Cdate%2Ctitle%2Clink"
        ))?;
        let mut chapters = vec![];
        for row in rows.as_array().ok_or(INVALID)? {
            let name = title(&row["title"]["rendered"])?;
            if !marker(&name) {
                continue;
            }
            let date = time::timestamp(&format!("{}Z", row["date"].as_str().ok_or(INVALID)?))
                .ok_or(INVALID)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, &row["id"].as_u64().ok_or(INVALID)?.to_string()),
                title: name,
                date_upload: Some(date),
                number: None,
            });
        }
        chapters.sort_by_key(|c| c.date_upload);
        for (i, c) in chapters.iter_mut().enumerate() {
            c.number = Some((i + 1) as f32);
        }
        Ok(chapters)
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let marker_post = self
            .chapters(key)?
            .into_iter()
            .find(|c| c.key == part)
            .ok_or(DENIED)?;
        let after = enc(&time::wp_before(marker_post.date_upload.ok_or(INVALID)?).ok_or(INVALID)?);
        let mut out = vec![];
        for page in 1..=20 {
            let data = api(&format!(
                "posts?categories={key}&after={after}&per_page=100&page={page}&orderby=date&order=asc&_fields=id%2Ctitle%2Ccontent"
            ))?;
            let rows = data.as_array().ok_or(INVALID)?;
            for (i, row) in rows.iter().enumerate() {
                if page == 1 && i == 0 {
                    if chapter_key(key, &row["id"].as_u64().ok_or(INVALID)?.to_string()) != part {
                        return Err(INVALID.into());
                    }
                } else if marker(&title(&row["title"]["rendered"])?) {
                    return Ok(out);
                }
                if let Some(url) = image(row)? {
                    out.push(url);
                }
                if out.len() > 512 {
                    return Err(LIMIT.into());
                }
            }
            if rows.len() < 100 {
                return Ok(out);
            }
        }
        Err(LIMIT.into())
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
