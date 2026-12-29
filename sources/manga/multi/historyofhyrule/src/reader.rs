//! Keiyoushi src/all/historyofhyrule, 79b9d048914d, Apache-2.0. See NOTICE.
use super::SITE;
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;

#[derive(Default)]
pub struct Provider;

use mihon_illustrated::links::{absolute, path};
use omnira_source_sdk::templates::catalog::Select;
use std::collections::HashSet;

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Category",
    options: &[
        ("All", ""),
        ("Manga", "manga"),
        ("Doujinshi", "doujinshi"),
        ("Comics", "comics"),
        ("4koma", "4koma"),
        ("Novels & Books", "book"),
        ("Zines", "zines"),
        ("Guides", "guide"),
        ("Misc", "misc"),
    ],
};

fn folder(route: &str) -> ResultOf<&str> {
    let (id, tail) = route
        .strip_prefix("publications/")
        .and_then(|s| s.split_once('/'))
        .ok_or(DENIED)?;
    if id.is_empty()
        || id.len() > 140
        || id.contains(['.', '?'])
        || tail.contains('/')
        || !(tail.is_empty() || tail.ends_with(".html"))
    {
        return Err(DENIED.into());
    }
    safe_path(route)?;
    Ok(id)
}

fn link(node: &Node, base: &str) -> ResultOf<String> {
    let href = node.attr("href").ok_or(INVALID)?;
    let route = path(&SITE, base, &href)?;
    Ok(format!("publications/{}/", folder(&route)?))
}

fn info(key: &str) -> ResultOf<(Node, BookDetails)> {
    let id = folder(key)?;
    if key != format!("publications/{id}/") {
        return Err(DENIED.into());
    }
    let route = format!("{key}index.html");
    let doc = Node::parse(&get(&format!("{}/{route}", SITE.base()))?)?;
    let mut title = None;
    let mut author = None;
    let mut version = None;
    for row in doc.select("#info p, #contrib p")? {
        let text = row.text();
        let mut rest = text.as_str();
        let labels: Vec<_> = row.select("strong")?.iter().map(Node::text).collect();
        for (i, label) in labels.iter().enumerate() {
            if label.to_lowercase().contains("version") && version.is_none() {
                version = Some(
                    label
                        .trim_start_matches("The ")
                        .trim_start_matches("An ")
                        .trim_end_matches(['!', '.'])
                        .to_string(),
                );
            }
            let Some((_, suffix)) = rest.split_once(label.as_str()) else {
                continue;
            };
            rest = suffix;
            let value = labels
                .get(i + 1)
                .and_then(|s| suffix.split_once(s.as_str()))
                .map(|p| p.0)
                .unwrap_or(suffix)
                .trim()
                .trim_start_matches(':')
                .trim();
            if value.is_empty() {
                continue;
            }
            match label.trim_end_matches(':').trim() {
                "Title" if title.is_none() => title = Some(value.to_owned()),
                name if author.is_none()
                    && ["Artist", "Author", "Circle"]
                        .iter()
                        .any(|k| name.starts_with(k)) =>
                {
                    author = Some(value.to_owned());
                }
                _ => {}
            }
        }
    }
    let cover_url = doc
        .select_first("img[src^='pages/']")?
        .and_then(|n| n.attr("src"))
        .and_then(|s| absolute(&SITE, &route, &s).ok());
    Ok((
        doc,
        BookDetails {
            key: key.into(),
            title: title.ok_or(INVALID)?,
            author,
            description: version,
            cover_url,
            status: Some("Completed".into()),
            genres: vec![],
        },
    ))
}

fn order(doc: &Node, route: &str) -> ResultOf<Vec<String>> {
    let mut front = None;
    let mut back = None;
    let mut rows = vec![];
    for link in doc.select("a[href]")? {
        let name = link.attr("href").ok_or(INVALID)?;
        let Some((stem, ext)) = name.rsplit_once('.') else {
            continue;
        };
        let ext = ext.to_ascii_lowercase();
        if !matches!(ext.as_str(), "jpeg" | "jpg" | "gif" | "png") {
            continue;
        }
        if stem.eq_ignore_ascii_case("cover") {
            front.get_or_insert(name);
            continue;
        }
        if stem.eq_ignore_ascii_case("back") {
            back.get_or_insert(name);
            continue;
        }
        let digits = stem.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let suffix = &stem[digits.len()..];
        if suffix.len() > 1 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(n) = digits.parse::<u32>() else {
            continue;
        };
        rows.push((n, suffix.to_string(), ext == "png", name));
    }
    rows.sort_by(|a, b| (a.0, &a.1, a.2).cmp(&(b.0, &b.1, b.2)));
    rows.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    if rows.is_empty() {
        return Err(INVALID.into());
    }
    front
        .into_iter()
        .chain(rows.into_iter().map(|r| r.3))
        .chain(back)
        .map(|s| absolute(&SITE, route, &s))
        .collect()
}

impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![CATEGORY.definition()]
    }

    fn browse(&self, _: &str, q: &str, page: u32, fields: &[FilterValue]) -> ResultOf<BookPage> {
        let selected = CATEGORY.selected(fields)?.unwrap_or("");
        let mut books = vec![];
        let mut seen = HashSet::new();
        let needle = q.to_lowercase();
        for &(_, category) in CATEGORY.options {
            if page != 1 || category.is_empty() || (!selected.is_empty() && selected != category) {
                continue;
            }
            let route = format!("publications/{category}_index.php");
            let doc = Node::parse(&get(&format!("{}/{route}", SITE.base()))?)?;
            let excluded: HashSet<_> = doc
                .select("p:has(a[name='unobtained']) + table")?
                .iter()
                .map(Node::outer_html)
                .collect();
            for table in doc.select("table")? {
                if excluded.contains(&table.outer_html()) {
                    continue;
                }
                let rows = table.select("tr")?;
                for pair in rows.windows(2) {
                    let title = pair[1].text().trim().to_string();
                    if title.is_empty() || !title.to_lowercase().contains(&needle) {
                        continue;
                    }
                    for a in pair[0].select("a[href]")? {
                        let Some(img) = a.select_first("img[src*='thumb']")? else {
                            continue;
                        };
                        let Ok(key) = link(&a, &route) else { continue };
                        if !seen.insert(key.clone()) {
                            continue;
                        }
                        let cover_url = img
                            .attr("src")
                            .and_then(|s| absolute(&SITE, &route, &s).ok());
                        books.push(BookItem {
                            key,
                            title: title.clone(),
                            author: None,
                            cover_url,
                        });
                    }
                }
            }
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        Ok(info(key)?.1)
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let (doc, book) = info(key)?;
        let mut rows = vec![ChapterItem {
            key: chapter_key(key, folder(key)?),
            title: book.description.unwrap_or_else(|| "Chapter".into()),
            number: None,
            date_upload: None,
        }];
        for p in doc.select("p")? {
            for a in p.select("a[href]")? {
                if a.select_first("img[src*='/extras/flags/']")?.is_none() {
                    continue;
                }
                let Ok(target) = link(&a, key) else { continue };
                let part = chapter_key(key, folder(&target)?);
                if rows.iter().any(|row| row.key == part) {
                    continue;
                }
                let text = p.text();
                let lang = text
                    .split_once("in ")
                    .or_else(|| text.split_once("for the "))
                    .and_then(|(_, s)| s.split_whitespace().next())
                    .filter(|s| s.chars().all(char::is_alphabetic));
                if let Some(lang) = lang {
                    rows.push(ChapterItem {
                        key: part,
                        title: format!("{lang} Language Version"),
                        number: None,
                        date_upload: None,
                    });
                }
            }
        }
        Ok(rows)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        let id = key.split_once("/chapter/").ok_or(DENIED)?.1;
        let path = format!("publications/{id}/pages/");
        order(
            &Node::parse(&get(&format!("{}/{path}", SITE.base()))?)?,
            &path,
        )
    }
}
