//! Keiyoushi VerComics.kt, ChoChoX, VCP and VMP. Preserve the selected
//! registration on all work and episode keys, even for identical slugs.
use crate::{GENRES_0, GENRES_1, GROUPED, ORIGINS, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SITE_FILTER: Select<'static, usize> = Select {
    id: "site",
    label: "Sitio",
    options: &[("VCP", 0), ("VMP", 1)],
};

fn profile(n: usize) -> (&'static str, &'static str) {
    match (GROUPED, n) {
        (true, 0) => ("vcp", "sex-comixxx"),
        (true, _) => ("vmp", "manga-hentai-xxx"),
        _ => ("chochox", "porno"),
    }
}

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![];
    if GROUPED {
        defs.push(SITE_FILTER.definition());
    }
    let mut options = vec![];
    for (label, _) in GENRES_0.iter().chain(GENRES_1) {
        if !options.iter().any(|s: &String| s == *label) {
            options.push(label.to_string());
        }
    }
    defs.push(FilterDef::Select {
        id: "genre".into(),
        label: "Género".into(),
        options,
    });
    defs
}

fn entry(path: &str) -> ResultOf<(&'static str, &str)> {
    let (section, rest) = path.split_once('/').ok_or(DENIED)?;
    let idx = (0..ORIGINS.len())
        .find(|i| profile(*i).0 == section)
        .ok_or(DENIED)?;
    if rest.len() > 320
        || rest
            .trim_end_matches('/')
            .split('/')
            .any(|p| p.is_empty() || !p.chars().all(|c| c.is_alphanumeric() || "-_".contains(c)))
    {
        return Err(DENIED.into());
    }
    Ok((ORIGINS[idx], rest))
}

pub fn validate(path: &str) -> ResultOf<()> {
    entry(path).map(|_| ())
}

fn src(el: &Node) -> Option<String> {
    for attr in ["data-src", "data-lazy-src", "srcset", "data-cfsrc", "src"] {
        if let Some(raw) = el.attr(attr) {
            if attr == "srcset" {
                if let Some(value) = raw
                    .split_whitespace()
                    .filter(|s| s.starts_with("https://"))
                    .max()
                {
                    return Some(value.trim_end_matches(',').into());
                }
            } else if !raw.is_empty() {
                return Some(raw);
            }
        }
    }
    None
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let idx = SITE_FILTER.selected(filters)?.unwrap_or(0);
    let origin = ORIGINS.get(idx).ok_or(DENIED)?;
    let (section, suffix) = profile(idx);
    let mut books = vec![];
    let path = if mode == "popular" {
        format!("{suffix}/page/{n}")
    } else if !q.is_empty() {
        let prefix = if GROUPED {
            format!("{suffix}/")
        } else {
            String::new()
        };
        format!("{prefix}page/{n}?s={}", encode(q))
    } else {
        let list = if idx == 0 { GENRES_0 } else { GENRES_1 };
        let label = filters
            .iter()
            .find(|f| f.id == "genre")
            .map(|f| f.value.as_str())
            .unwrap_or("Ver todos");
        let (_, slug) = list
            .iter()
            .find(|(name, _)| *name == label)
            .ok_or(UNSUPPORTED)?;
        if slug.is_empty() {
            if n > 1 {
                return Ok(BookPage {
                    books,
                    has_next_page: false,
                });
            }
            String::new()
        } else {
            let taxonomy = if GROUPED { "tags" } else { "tag" };
            format!("{taxonomy}/{slug}/page/{n}")
        }
    };
    let doc = document(&format!("{origin}/{path}"))?;
    let (sections, rows, selector, next) = if GROUPED {
        (
            "section.pp-section",
            "article.pp-card:not(.pp-card-pinned)",
            "a.pp-card-link",
            "a.next.page-numbers",
        )
    } else {
        (
            "header:has(h1) ~ *",
            ".entry",
            "a.popimg",
            "div.wp-pagenavi > span.current + a",
        )
    };
    for group in doc.select(sections)? {
        if GROUPED && group.select_first(".pp-random-more")?.is_some() {
            continue;
        }
        for card in group.select(rows)? {
            let Some(a) = card.select_first(selector)? else {
                continue;
            };
            let raw = a.attr("href").ok_or(BAD)?;
            let slug = raw
                .strip_prefix(*origin)
                .unwrap_or(&raw)
                .strip_prefix('/')
                .ok_or(DENIED)?;
            let key = format!("{section}/{slug}");
            validate(&key)?;
            let img = a.select_first("img:not(noscript img)")?;
            let title = if GROUPED {
                a.select_first("h3.pp-card-title")?.ok_or(BAD)?.text()
            } else {
                img.as_ref().and_then(|el| el.attr("alt")).ok_or(BAD)?
            };
            let thumb = img
                .as_ref()
                .and_then(src)
                .and_then(|s| image(origin, &s).ok());
            books.push(book(&key, &title, thumb.as_deref())?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(next)?.is_some(),
    })
}

fn publication(path: &str) -> ResultOf<(BookDetails, String)> {
    let (site, slug) = entry(path)?;
    let body = fetch(&format!("{site}/{slug}"), false)?;
    let doc = Node::parse(&body)?;
    let mut genres = vec![];
    if GROUPED {
        doc.select_first("article.pp-single")?.ok_or(BAD)?;
        genres.extend(
            doc.select("div.pp-taglist a.pp-tag")?
                .iter()
                .filter_map(genre),
        );
    } else {
        doc.select_first("div.tax_post")?.ok_or(BAD)?;
        for tax in doc.select("div.tax_box")? {
            if tax
                .select_first("div.title")?
                .is_some_and(|el| el.text().contains("Etiquetas"))
            {
                genres.extend(tax.select("a[rel=tag]")?.iter().filter_map(genre));
            }
        }
    }
    // The Kotlin extension carries the listing title into its update. ABI 1
    // receives only the work key, so use the document title on a refresh.
    let title = doc.select_first("title")?.ok_or(BAD)?.text();
    let details = BookDetails {
        key: format!("{}/{path}", ORIGINS[0]),
        title,
        genres,
        author: None,
        description: None,
        cover_url: None,
        status: Some("Completed".into()),
    };
    Ok((details, body))
}

fn genre(node: &Node) -> Option<String> {
    let raw = node.text();
    let text = raw.trim();
    let mut chars = text.strip_prefix('#').unwrap_or(text).trim().chars();
    Some(chars.next()?.to_uppercase().chain(chars).collect())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    publication(path).map(|(details, _)| details)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut index = Index::from(ChapterPage {
        chapters: vec![],
        has_next_page: false,
    });
    if n == 1 {
        let (details, body) = publication(path)?;
        index
            .page
            .chapters
            .push(chapter(path, "1", &details.title, None)?);
        index.publication = Publication::titled(&details.title);
        // The one-shot index and its pages share a single document. Keep it
        // only for this invocation, after validating the selected site's key.
        index.publication.current_index = Some(Value::String(body));
    }
    Ok(index)
}

pub fn images(path: &Selection<'_>, _: &str) -> ResultOf<Images> {
    let (site, slug) = entry(path)?;
    let doc = Node::parse(path.index()?.as_str().ok_or(BAD)?)?;
    let directory = slug.rsplit_once('/').map_or("", |(parent, _)| parent);
    let base = format!("{site}/{directory}");
    let selector = if GROUPED {
        "div.pp-comic-content img"
    } else {
        "div.wp-content p > img:not(noscript img), div.wp-content div#lector > img:not(noscript img), div.wp-content > figure img:not(noscript img), div.wp-content > img, div.wp-content > p img, div.post-imgs > img"
    };
    let mut urls = vec![];
    for img in doc.select(selector)? {
        urls.push(image(&base, &src(&img).ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
