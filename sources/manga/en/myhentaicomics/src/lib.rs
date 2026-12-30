//! MyHentaiComics. Resolve page names only from an indexed gallery. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
#[derive(Default)]
struct Provider;
static SITE: Site = Site {
    id: "org.omnira.en.myhentaicomics",
    name: "MyHentaiComics",
    lang: "en",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: true,
    origins: &[
        "https://myhentaicomics.com",
        "https://cdn.myhentaicomics.com",
    ],
    description: "MyHentaiComics listings and numbered gallery slides.",
};
const SORT: Select<'static> = Select {
    id: "order",
    label: "Sort by",
    options: &[
        ("Newest", "gallery"),
        ("Most Viewed", "views"),
        ("Most Favorited", "favorites"),
        ("Most Commented", "comments"),
        ("Longest", "amount"),
    ],
};
fn document(path: &str) -> ResultOf<Node> {
    safe_path(path)?;
    if path.starts_with('/') || path.contains(':') {
        return Err(DENIED.into());
    }
    Node::parse(&get(&format!("{}/{path}", SITE.base()))?)
}
fn cover(path: &str, n: &Node) -> Option<String> {
    links::absolute(&SITE, path, &n.attr("src")?.replace(' ', "%20")).ok()
}
impl Reader for Provider {
    fn site(&self) -> &'static Site {
        &SITE
    }
    fn filters(&self) -> Vec<FilterDef> {
        vec![
            SORT.definition(),
            FilterDef::Text {
                id: "category".into(),
                label: "Category ID".into(),
            },
        ]
    }
    fn browse(&self, list: &str, q: &str, page: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
        let path = match list {
            "popular" => format!("views/{page}"),
            "latest" => format!("gallery/{page}"),
            _ if !q.is_empty() => format!("search/{page}?query={}", enc(q)),
            _ => {
                if let Some(v) = f
                    .iter()
                    .find(|v| v.id == "category" && !v.value.trim().is_empty())
                {
                    format!(
                        "gallery/category/{}/{page}",
                        v.value.trim().parse::<u32>().map_err(|_| INVALID)?
                    )
                } else {
                    format!("{}/{page}", SORT.selected(f)?.unwrap_or("gallery"))
                }
            }
        };
        let d = document(&path)?;
        let mut books = vec![];
        for a in d.select("li.item:not(.image-block) .comic-inner a")? {
            let key = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
            books.push(BookItem {
                key,
                title: a.select_first("h2.comic-name")?.ok_or(INVALID)?.text(),
                author: None,
                cover_url: a.select_first("img")?.and_then(|n| cover(&path, &n)),
            });
        }
        Ok(BookPage {
            books,
            has_next_page: d.select_first("li.next a")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let d = document(key)?;
        let info = d.select_first("div.comic-description")?.ok_or(INVALID)?;
        let mut genres = vec![];
        let mut author = None;
        for name in ["category", "artist", "group"] {
            let names = info
                .select(&format!("a[href*='/gallery/{name}/']"))?
                .iter()
                .map(|n| n.text())
                .collect::<Vec<_>>();
            if name == "artist" && !names.is_empty() {
                author = Some(names.join(", "));
            }
            genres.extend(names);
        }
        Ok(BookDetails {
            key: key.into(),
            title: info.select_first("h1")?.ok_or(INVALID)?.text(),
            author,
            genres,
            status: Some("Completed".into()),
            description: info
                .select("div")?
                .iter()
                .map(|n| n.text())
                .find(|s| s.starts_with("Pages:")),
            cover_url: d
                .select_first("div.comic-cover img")?
                .and_then(|n| cover(key, &n)),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let Some(href) = document(key)?
            .select_first("div.comic-cover a")?
            .and_then(|n| n.attr("href"))
        else {
            return Ok(vec![]);
        };
        let path = links::path(&SITE, key, &href)?;
        let id = path
            .strip_prefix("gallery/show/")
            .and_then(|v| v.split('/').next())
            .filter(|s| !s.is_empty())
            .ok_or(INVALID)?;
        Ok(vec![ChapterItem {
            key: chapter_key(key, id),
            title: "Chapter 1".into(),
            number: Some(1.),
            date_upload: None,
        }])
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(key)?.iter().any(|c| c.key == part) {
            return Err(DENIED.into());
        }
        let id = part.strip_prefix(&chapter_key(key, "")).ok_or(DENIED)?;
        let path = format!("gallery/show/{id}/1");
        let d = document(&path)?;
        let raw = d
            .select_first("ul.gallery-slide li img")?
            .and_then(|n| n.attr("src"))
            .ok_or(INVALID)?;
        let image = links::absolute(&SITE, &path, &raw.replace(' ', "%20"))?;
        let (base, name) = image.rsplit_once('/').ok_or(INVALID)?;
        let ext = name.strip_prefix("001.").ok_or(INVALID)?;
        if !ext
            .split('?')
            .next()
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        {
            return Err(INVALID.into());
        }
        let mut total = 1;
        for a in d.select("ul li a[href*='/gallery/show/']")? {
            let p = links::path(&SITE, &path, &a.attr("href").ok_or(INVALID)?)?;
            if let Some(n) = p
                .strip_prefix(&format!("gallery/show/{id}/"))
                .and_then(|s| s.parse::<u32>().ok())
            {
                total = total.max(n);
            }
        }
        if total > 512 {
            return Err(LIMIT.into());
        }
        (1..=total)
            .map(|n| SITE.image(&format!("{base}/{n:03}.{ext}")))
            .collect()
    }
}
type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
