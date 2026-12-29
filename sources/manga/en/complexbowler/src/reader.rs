//! Keiyoushi src/en/complexbowler, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

fn projects() -> ResultOf<Vec<(BookItem, Option<String>)>> {
    let doc = Node::parse(&get(&format!("{}/", SITE.base()))?)?;
    let mut books = vec![];
    for section in doc.select(".project-section")? {
        let heading = section.select_first("h2")?.map(|n| n.text().to_lowercase());
        let status = match heading.as_deref() {
            Some("ongoing projects") => Some("Ongoing".to_string()),
            Some("completed projects") => Some("Completed".to_string()),
            _ => None,
        };
        for a in section.select("a[href]")? {
            let Some(img) = a.select_first("img[alt]")? else {
                continue;
            };
            let key = links::path(&SITE, "", &a.attr("href").ok_or(INVALID)?)?;
            let cover_url = img
                .attr("src")
                .and_then(|url| links::absolute(&SITE, "", &url).ok());
            books.push((
                BookItem {
                    key,
                    title: img.attr("alt").ok_or(INVALID)?,
                    cover_url,
                    author: None,
                },
                status.clone(),
            ));
        }
    }
    Ok(books)
}

fn project(key: &str) -> ResultOf<(BookItem, Option<String>, Node)> {
    let (item, status) = projects()?
        .into_iter()
        .find(|(v, _)| v.key == key)
        .ok_or(DENIED)?;
    let doc = Node::parse(&get(&format!("{}/{key}", SITE.base()))?)?;
    Ok((
        item,
        status,
        doc.select_first(".project-section")?.ok_or(INVALID)?,
    ))
}

enum Chapter {
    Local(String),
    Album(String),
}

fn index(key: &str) -> ResultOf<Vec<(ChapterItem, Chapter)>> {
    let (_, _, doc) = project(key)?;
    let mut rows = vec![];
    for link in doc.select(".chapter-list li a")? {
        let href = link.attr("href").ok_or(INVALID)?;
        let (id, route) = if let Some(rest) = href.strip_prefix("https://cubari.moe/read/imgchest/")
        {
            let album = rest.split('/').next().ok_or(INVALID)?;
            if album.is_empty() || !album.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(DENIED.into());
            }
            (format!("imgchest/{album}"), Chapter::Album(album.into()))
        } else {
            let path = links::path(&SITE, key, &href)?;
            (format!("local/{path}"), Chapter::Local(path))
        };
        rows.push((
            ChapterItem {
                key: chapter_key(key, &id),
                title: link.text(),
                number: None,
                date_upload: None,
            },
            route,
        ));
    }
    rows.reverse();
    Ok(rows)
}

fn album_images(album: &str) -> ResultOf<Vec<String>> {
    let doc = Node::parse(&get(&format!("{}/p/{album}", SITE.origins[1]))?)?;
    let payload = doc
        .select_first("#app")?
        .and_then(|n| n.attr("data-page"))
        .ok_or(INVALID)?;
    let page: serde_json::Value = serde_json::from_str(&payload).map_err(|_| INVALID)?;
    let mut images = std::collections::BTreeMap::new();
    for row in page["props"]["post"]["files"].as_array().ok_or(INVALID)? {
        let pos = row["position"].as_u64().ok_or(INVALID)?;
        let src = SITE.image(row["link"].as_str().ok_or(INVALID)?)?;
        if images.insert(pos, src).is_some() {
            return Err(INVALID.into());
        }
    }
    Ok(images.into_values().collect())
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, page: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let books = if page == 1 {
            projects()?
                .into_iter()
                .map(|v| v.0)
                .filter(|v| v.title.to_lowercase().contains(&q.to_lowercase()))
                .collect()
        } else {
            vec![]
        };
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let (item, status, doc) = project(key)?;
        let desc = doc
            .select("p")?
            .iter()
            .map(Node::text)
            .collect::<Vec<_>>()
            .join("\n\n");
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            status,
            cover_url: item.cover_url,
            author: None,
            description: (!desc.is_empty()).then_some(desc),
            genres: vec![],
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(index(key)?.into_iter().map(|(c, _)| c).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, route) = index(key)?
            .into_iter()
            .find(|(c, _)| c.key == part)
            .ok_or(DENIED)?;
        let path = match route {
            Chapter::Album(id) => return album_images(&id),
            Chapter::Local(path) => path,
        };
        let doc = Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?;
        for node in doc.select("script")? {
            let script = node.outer_html();
            let Some((_, after)) = script.split_once("input_images") else {
                continue;
            };
            let Some(value) = after.trim_start().strip_prefix('=').map(str::trim_start) else {
                continue;
            };
            let Some(array) = value
                .strip_prefix('[')
                .and_then(|s| s.split_once(']'))
                .map(|p| p.0)
            else {
                continue;
            };
            return array
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|item| {
                    let url: String = serde_json::from_str(item).map_err(|_| INVALID)?;
                    SITE.image(&url)
                })
                .collect();
        }
        Err(INVALID.into())
    }
}
