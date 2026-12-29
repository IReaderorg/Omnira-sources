//! Keiyoushi src/all/{mangalotus,yaoimangaonline} 79b9d048914d Apache-2.0.
//! See each guest NOTICE for attribution.
use mihon_illustrated::*;
use omnira_source_sdk::{
    host::html::Node, simple::encode_query_component as enc, templates::catalog::Select,
};
use std::marker::PhantomData;
pub trait Config: Default {
    const LOTUS: bool;
    fn site() -> &'static Site;
}
#[derive(Default)]
pub struct Herald<C: Config>(PhantomData<C>);
fn languages<C: Config>() -> Select<'static> {
    Select {
        id: "language",
        label: "Language",
        options: if C::LOTUS {
            &[
                ("All", "multi"),
                ("English", "en"),
                ("日本語", "ja"),
                ("中文", "zh"),
                ("한국어", "ko"),
            ]
        } else {
            &[
                ("All", "multi"),
                ("English", "en"),
                ("日本語", "ja"),
                ("中文", "zh"),
                ("한국어", "ko"),
                ("Español", "es"),
            ]
        },
    }
}
fn tag<C: Config>(lang: &str) -> ResultOf<&'static str> {
    Ok(match (C::LOTUS, lang) {
        (_, "multi") => "",
        (_, "ko") => "korean",
        (false, "es") => "spanish",
        (true, "en") => "english",
        (true, "ja") => "japanese",
        (true, "zh") => "chinese",
        (false, "en") => "english-yaoi",
        (false, "ja") => "japanese-yaoi",
        (false, "zh") => "chinese-yaoi",
        _ => return Err(DENIED.into()),
    })
}
fn slug(p: &str) -> ResultOf<&str> {
    safe_path(p)?;
    if p.contains(['/', ':', '?']) || p.starts_with("wp-") {
        return Err(DENIED.into());
    }
    Ok(p)
}
fn work<C: Config>(key: &str) -> ResultOf<&str> {
    let (lang, id) = key.split_once('/').ok_or(DENIED)?;
    tag::<C>(lang)?;
    slug(id)
}
fn document<C: Config>(path: &str) -> ResultOf<Node> {
    let site = C::site();
    if !site.nsfw {
        return Err(DENIED.into());
    }
    let doc = Node::parse(&get(&format!("{}/{path}", site.base()))?)?;
    if doc.select_first("article.herald-single")?.is_none()
        || doc.select_first(".post-password-form")?.is_some()
        || doc
            .select(".entry-content > p")?
            .iter()
            .any(|p| p.text().contains("You need to login"))
    {
        return Err(DENIED.into());
    }
    Ok(doc)
}
fn parts<C: Config>(key: &str) -> ResultOf<Vec<(ChapterItem, String)>> {
    let id = work::<C>(key)?;
    let path = format!("{id}/");
    let doc = document::<C>(&path)?;
    let mut out = vec![];
    for a in doc.select(".mpp-toc a")? {
        let target = links::path(C::site(), &path, &a.attr("href").ok_or(INVALID)?)?;
        let part = target
            .strip_prefix(&path)
            .ok_or(DENIED)?
            .trim_end_matches('/');
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(DENIED.into());
        }
        let name = if part.is_empty() { "root" } else { part };
        let info = ChapterItem {
            key: chapter_key(key, name),
            title: a.text(),
            number: part.parse().ok(),
            date_upload: None,
        };
        out.push((info, target));
    }
    if out.is_empty() {
        out.push((
            ChapterItem {
                key: chapter_key(key, "root"),
                title: "Chapter".into(),
                number: None,
                date_upload: None,
            },
            path,
        ));
    }
    out.last_mut().ok_or(INVALID)?.0.date_upload = doc
        .select_first("meta[property='article:published_time']")?
        .and_then(|n| time::timestamp(&n.attr("content")?));
    Ok(out)
}
fn thumb(raw: &str) -> String {
    if let Some((stem, ext)) = raw.rsplit_once('.')
        && let Some((base, size)) = stem.rsplit_once('-')
        && let Some((width, height)) = size.split_once('x')
        && width.parse::<u32>().is_ok()
        && height.parse::<u32>().is_ok()
    {
        return format!("{base}.{ext}");
    }
    raw.into()
}
impl<C: Config> Reader for Herald<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }
    fn language<'a>(&self, key: &'a str) -> &'a str {
        key.split_once('/').map(|v| v.0).unwrap_or("multi")
    }
    fn filters(&self) -> Vec<FilterDef> {
        let mut out = vec![
            languages::<C>().definition(),
            FilterDef::Text {
                id: "category".into(),
                label: "Category ID".into(),
            },
        ];
        if !C::LOTUS {
            out.push(FilterDef::Text {
                id: "tags".into(),
                label: "Tag slugs, comma separated".into(),
            });
        }
        out
    }
    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        fields: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if page == 0 {
            return Err(INVALID.into());
        }
        let langs = languages::<C>();
        let lang = langs.selected(fields)?.unwrap_or("multi");
        let language_tag = tag::<C>(lang)?;
        let site = C::site();
        let mut p = String::new();
        if let Some(s) = q.strip_prefix(&format!("{}/", site.base())) {
            let mut seg = s.trim_end_matches('/').split('/');
            let id = slug(seg.next().ok_or(DENIED)?)?;
            if seg.next().is_some_and(|n| n.parse::<u32>().is_err()) || seg.next().is_some() {
                return Err(DENIED.into());
            }
            let b = self.details(&format!("{lang}/{id}"))?;
            return Ok(BookPage {
                books: vec![BookItem {
                    key: b.key,
                    title: b.title,
                    author: b.author,
                    cover_url: b.cover_url,
                }],
                has_next_page: false,
            });
        }
        if listing == "search" {
            p = format!("page/{page}/?s={}", enc(q));
            let field = |id: &str| {
                fields
                    .iter()
                    .find(|v| v.id == id)
                    .map(|v| v.value.trim())
                    .unwrap_or("")
            };
            let cat = field("category");
            if !cat.is_empty() {
                let cat = cat.parse::<u32>().map_err(|_| INVALID)?;
                if (C::LOTUS && cat == 4) || (!C::LOTUS && matches!(cat, 3017 | 2009)) {
                    return Err(DENIED.into());
                }
                p.push_str(&format!("&cat={cat}"));
            }
            let mut tags = vec![];
            if !language_tag.is_empty() {
                tags.push(language_tag);
            }
            if !C::LOTUS {
                for raw in field("tags")
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    if !language_tag.is_empty()
                        && langs
                            .options
                            .iter()
                            .any(|v| tag::<C>(v.1).ok() == Some(raw))
                    {
                        continue;
                    }
                    tags.push(slug(raw)?);
                }
            }
            if !tags.is_empty() {
                p.push_str(&format!("&tag={}", enc(&tags.join("+"))));
            }
        } else {
            if !language_tag.is_empty() {
                p.push_str(&format!("tag/{language_tag}/"));
            }
            if page > 1 {
                p.push_str(&format!("page/{page}/"));
            }
        }
        let doc = Node::parse(&get(&format!("{}/{p}", site.base()))?)?;
        let sel = if C::LOTUS {
            ".post:not(.sticky):not(.category-yaoi-anime-online) > div > a"
        } else {
            ".post:not(.sticky):not(.category-gay-movies):not(.category-yaoi-anime) > div > a"
        };
        let mut books = vec![];
        for a in doc.select(sel)? {
            let path = links::path(site, &p, &a.attr("href").ok_or(INVALID)?)?;
            let id = slug(path.trim_end_matches('/'))?;
            let cover_url = a
                .select_first("img")?
                .and_then(|n| links::absolute(site, &p, &thumb(&n.attr("src")?)).ok());
            books.push(BookItem {
                key: format!("{lang}/{id}"),
                title: a.attr("title").ok_or(INVALID)?,
                author: None,
                cover_url,
            });
        }
        Ok(BookPage {
            books,
            has_next_page: doc.select_first(".herald-pagination > .next")?.is_some(),
        })
    }
    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let doc = document::<C>(&format!("{}/", work::<C>(key)?))?;
        let title = doc.select_first("h1.entry-title")?.ok_or(INVALID)?.text();
        let title = if C::LOTUS {
            title
        } else {
            title
                .rsplit_once(" by ")
                .map(|v| v.0.to_owned())
                .unwrap_or(title)
        };
        let mut authors = vec![];
        let mut genres = vec![];
        for link in doc.select(".meta-category a, .meta-tags > a")? {
            let href = link.attr("href").unwrap_or_default();
            if !C::LOTUS && href.contains("/mangaka/") {
                authors.push(link.text());
            } else if C::LOTUS
                || !href
                    .split_once("/yaoi-webtoons/")
                    .is_some_and(|v| !v.1.is_empty())
            {
                genres.push(link.text());
            }
        }
        let mut lines = vec![];
        for p in doc.select(".entry-content > p")? {
            if p.select_first("img")?.is_none() {
                lines.push(p.text());
            }
        }
        let classes = doc
            .select_first("article.herald-single")?
            .and_then(|n| n.attr("class"))
            .unwrap_or_default();
        let has = |s: &str| classes.split_whitespace().any(|c| c == s);
        let status = if !C::LOTUS && has("category-ongoing") {
            Some("Ongoing")
        } else if has("tag-completed-yaoi-manga")
            || (!C::LOTUS && (has("category-completed") || has("tag-completed-yaoi-manhwa")))
        {
            Some("Completed")
        } else if !C::LOTUS && has("category-hiatus") {
            Some("Hiatus")
        } else {
            None
        };
        Ok(BookDetails {
            key: key.into(),
            title,
            author: (!authors.is_empty()).then(|| authors.join(", ")),
            genres,
            description: Some(lines.join("\n\n")),
            status: status.map(String::from),
            cover_url: doc
                .select_first("meta[property='og:image']")?
                .and_then(|n| self.site().image(&n.attr("content")?).ok()),
        })
    }
    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        Ok(parts::<C>(key)?.into_iter().map(|v| v.0).collect())
    }
    fn images(&self, key: &str, part: &str) -> ResultOf<Vec<String>> {
        let (_, p) = parts::<C>(key)?
            .into_iter()
            .find(|v| v.0.key == part)
            .ok_or(DENIED)?;
        document::<C>(&p)?
            .select(".entry-content img")?
            .iter()
            .map(|n| {
                let raw = n.attr("src").ok_or(INVALID)?;
                let raw = if C::LOTUS {
                    raw.replacen("http://", "https://", 1)
                } else {
                    raw
                };
                links::absolute(self.site(), &p, &raw)
            })
            .collect()
    }
}
