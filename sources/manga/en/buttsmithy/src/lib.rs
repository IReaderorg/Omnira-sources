//! InCase menu, strip navigation and Alfie chapter archives. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::host::html::Node;
use std::collections::BTreeSet;
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.buttsmithy",
    name: "Buttsmithy",
    lang: "en",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: false,
    origins: &["https://incase.buttsmithy.com", "https://buttsmithy.com"],
    description: "InCase comics and Alfie chapter archives.",
};
fn site(main: bool) -> Site {
    Site {
        origins: if main {
            &SITE.origins[1..]
        } else {
            &SITE.origins[..1]
        },
        ..SITE
    }
}
fn doc(s: &Site, p: &str) -> ResultOf<Node> {
    if !p.is_empty() {
        safe_path(p)?;
    }
    Node::parse(&get(&format!("{}/{p}", s.base()))?)
}
fn item(key: String, title: String) -> BookItem {
    BookItem {
        key,
        title,
        author: Some("InCase".into()),
        cover_url: None,
    }
}
fn index() -> ResultOf<Vec<BookItem>> {
    let mut out = vec![item("alfie".into(), "Alfie".into())];
    let s = site(false);
    for n in doc(&s,"")?.select("#menu-item-331 .menu-item-type-custom a[href], #menu-item-38 .menu-item-type-custom a[href]")? {
        let title=n.text();
        if title.contains("Alfie") { continue; }
        let path=links::path(&s,"",&n.attr("href").ok_or(INVALID)?)?;
        if path.contains("/chapter/") { return Err(INVALID.into()); }
        out.push(item(path,title));
    }
    Ok(out)
}
fn part_path(path: &str, d: &Node, s: &Site, selector: &str) -> ResultOf<Option<String>> {
    d.select_first(selector)?
        .and_then(|a| a.attr("href"))
        .filter(|v| !v.is_empty())
        .map(|v| links::path(s, path, &v))
        .transpose()
}
fn number(s: &str) -> Option<f32> {
    let rest = s.trim_start_matches(|c: char| !c.is_ascii_digit());
    rest[..rest
        .bytes()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count()]
        .parse()
        .ok()
}
fn archive(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let s = site(true);
    let mut out = vec![];
    for option in doc(&s, "")?.select("#chapter option.level-0")? {
        let path = links::path(&s, "", &option.attr("value").ok_or(INVALID)?)?;
        let title = option.text();
        out.push((
            ChapterItem {
                key: chapter_key(key, &path),
                number: number(&title),
                title,
                date_upload: None,
            },
            path,
        ));
    }
    out.sort_by(|a, b| {
        a.0.number
            .unwrap_or(f32::MAX)
            .total_cmp(&b.0.number.unwrap_or(f32::MAX))
    });
    Ok(out)
}
fn strips(key: &str, wanted: Option<&str>) -> ResultOf<Vec<(ChapterItem, String)>> {
    if !index()?.iter().any(|b| b.key == key) {
        return Err(DENIED.into());
    }
    let s = site(false);
    let mut p = key.to_owned();
    let mut d = doc(&s, &p)?;
    if let Some(first) = part_path(&p, &d, &s, "a.comic-nav-first")?
        && first != p
    {
        p = first;
        d = doc(&s, &p)?;
    }
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    loop {
        if !seen.insert(p.clone()) {
            return Err(INVALID.into());
        }
        let img = d.select_first("#comic img")?.ok_or(INVALID)?;
        let chapter = ChapterItem {
            key: chapter_key(key, &p),
            title: img.attr("alt").ok_or(INVALID)?,
            date_upload: None,
            number: None,
        };
        let done = wanted == Some(chapter.key.as_str());
        let raw = img.attr("src").ok_or(INVALID)?;
        out.push((chapter, links::absolute(&s, &p, &raw)?));
        if done {
            break;
        }
        let Some(next) = part_path(&p, &d, &s, ".comic-nav-next")? else {
            break;
        };
        if seen.len() >= 6 {
            return Err(LIMIT.into());
        }
        p = next;
        d = doc(&s, &p)?;
    }
    Ok(out)
}
fn original(url: String) -> String {
    if let Some((base, ext)) = url.rsplit_once('.')
        && let Some((stem, size)) = base.rsplit_once('-')
        && let Some((w, h)) = size.split_once('x')
        && w.parse::<u32>().is_ok()
        && h.parse::<u32>().is_ok()
        && ext.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return format!("{stem}.{ext}");
    }
    url
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn browse(&self, _: &str, q: &str, _: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
        let q = q.trim();
        let mut books = index()?;
        if q == "https://buttsmithy.com" || q.starts_with("https://buttsmithy.com/") {
            books.truncate(1);
        } else if let Some(p) = q.strip_prefix("https://incase.buttsmithy.com/") {
            let s = site(false);
            let first = part_path(p, &doc(&s, p)?, &s, "a.comic-nav-first")?;
            books.retain(|b| b.key == p || first.as_ref() == Some(&b.key));
        } else {
            books.retain(|b| b.title.to_lowercase().contains(&q.to_lowercase()));
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let b = index()?.into_iter().find(|b| b.key == key).ok_or(DENIED)?;
        let mut genres = vec!["NSFW".into()];
        if key == "alfie" {
            genres.insert(0, "fantasy".into());
        }
        Ok(BookDetails {
            key: b.key,
            title: b.title,
            author: b.author,
            description: None,
            cover_url: None,
            genres,
            status: (key != "alfie").then(|| "Completed".into()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let rows = if key == "alfie" {
            archive(key)?
        } else {
            strips(key, None)?
        };
        Ok(rows.into_iter().map(|r| r.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if key != "alfie" {
            let (_, url) = strips(key, Some(part))?
                .into_iter()
                .find(|v| v.0.key == part)
                .ok_or(DENIED)?;
            return Ok(vec![url]);
        }
        let (_, p) = archive(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        let s = site(true);
        let path = part_path(&p, &doc(&s, &p)?, &s, ".comic-chapter a")?.ok_or(INVALID)?;
        let first = doc(&s, &path)?;
        let pages = first
            .select_first(".paginav-pages")?
            .and_then(|n| n.text().rsplit_once(" of ")?.1.parse::<u32>().ok())
            .unwrap_or(1);
        if pages > 5 {
            return Err(LIMIT.into());
        }
        let mut out = vec![];
        for page in 1..=pages {
            let next;
            let url = if page == 1 {
                path.clone()
            } else {
                format!("{}/page/{page}", path.trim_end_matches('/'))
            };
            let d = if page == 1 {
                &first
            } else {
                next = doc(&s, &url)?;
                &next
            };
            for img in d.select(".comic-thumbnail-in-archive img")? {
                out.push(original(links::absolute(
                    &s,
                    &url,
                    &img.attr("src").ok_or(INVALID)?,
                )?));
            }
        }
        out.reverse();
        Ok(out)
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
