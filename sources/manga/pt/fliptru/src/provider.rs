use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Gênero",
    options: &[
        ("Todos os gêneros", ""),
        ("Ação", "acao"),
        ("Adulto", "adulto"),
        ("Aventura", "aventura"),
        ("Comédia", "comedia"),
        ("Drama", "drama"),
        ("Educação", "educacao"),
        ("Esportes", "esportes"),
        ("Fantasia", "fantasia"),
        ("Ficção Científica", "ficcao-cientifica"),
        ("LGBTQIA+", "lgbtqia"),
        ("Mistério", "misterio"),
        ("Não-ficção", "nao-ficcao"),
        ("Policial", "policial"),
        ("Romance", "romance"),
        ("Slice of Life", "slice-life"),
        ("Suspense", "suspense"),
        ("Terror", "terror"),
        ("Tirinhas", "tirinhas"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comic/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n > 1 && (mode == "popular" || !q.is_empty()) {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if let Some(rest) = q.strip_prefix(&format!("{SITE}/comic/")) {
        let path = format!("comic/{}", rest.split('/').next().ok_or(BAD)?);
        validate(&path)?;
        let row = details(&path)?;
        books.push(BookItem {
            key: row.key,
            title: row.title,
            author: row.author,
            cover_url: row.cover_url,
        });
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if !q.is_empty() {
        let rows = json(&format!(
            "{SITE}/search/?term={}",
            encode_query_component(q)
        ))?;
        for row in array(&rows)? {
            let Some(raw) = row["url"].as_str().filter(|s| s.starts_with("/comic/")) else {
                continue;
            };
            let path = local_path(raw)?.trim_end_matches("/info").to_string();
            validate(&path)?;
            let label = required(&row["label"])?;
            let name = label.split_once(" - @").map_or(label, |(s, _)| s);
            books.push(book(&path, name, None)?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut url = match (mode, GENRE.selected(filters)?) {
        ("popular", _) => format!("{SITE}/most_popular_list/"),
        ("search", Some(v)) if !v.is_empty() => format!("{SITE}/category/{v}"),
        _ => format!("{SITE}/comics/all"),
    };
    if n > 1 {
        url.push_str(&format!("?page={n}"));
    }
    let doc = document(&url)?;
    let mut seen = std::collections::BTreeSet::new();
    for a in doc.select("a.comic-card[href^='/comic/']")? {
        let path = href(&a)?;
        validate(&path)?;
        let Some(title) = a
            .attr("data-title")
            .filter(|s| !s.is_empty())
            .or(field(&a, "h3")?)
        else {
            continue;
        };
        let style = a.attr("style").unwrap_or_default();
        let cover = style
            .split_once("url(")
            .and_then(|(_, tail)| tail.split_once(')'))
            .map(|(s, _)| s);
        if seen.insert(path.clone()) {
            books.push(book(&path, &title, cover)?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: mode != "popular" && doc.select_first("#loadMoreComics a")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut data = Value::Null;
    for script in doc.select("script[type='application/ld+json']")? {
        let raw = script.outer_html();
        let Some((_, tail)) = raw.split_once('>') else {
            continue;
        };
        let Some((body, _)) = tail.rsplit_once("</script>") else {
            continue;
        };
        if let Ok(v) = serde_json::from_str::<Value>(body)
            && v["@type"] == "ComicSeries"
        {
            data = v;
            break;
        }
    }
    let read = |name: &str| {
        data[name]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let src = read("image").or(attr(&doc, "meta[property='og:image']", "content")?);
    let genres = data["genre"]
        .as_str()
        .into_iter()
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(BookDetails {
        key,
        title: read("name").or(field(&doc, "h1")?).ok_or(BAD)?,
        author: data["author"]["name"].as_str().map(str::to_owned),
        description: read("description").or(attr(
            &doc,
            "meta[property='og:description']",
            "content",
        )?),
        cover_url: cover(src.as_deref()),
        genres,
        status: None,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let mut seen = std::collections::BTreeSet::new();
        let prefix = format!("{}/", path.trim_end_matches('/'));
        for a in doc.select("#chapterListContainer .chapter-list-item a[href]")? {
            let route = href(&a)?;
            let id = route.strip_prefix(&prefix).ok_or(DENIED)?;
            if seen.insert(id.to_string()) {
                let slug = id.split('/').next().ok_or(BAD)?;
                let mut name = a.text();
                if name.is_empty() {
                    name = format!("Capítulo {slug}");
                }
                chapters.push(chapter(path, id, &name, slug.parse().ok())?);
            }
        }
        chapters.sort_by(|a, b| {
            b.number
                .partial_cmp(&a.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let route = format!("{}/{id}", path.trim_end_matches('/'));
    linked_images(
        &route,
        "div.comic_page_image img",
        &["data-src", "src"],
        true,
    )
}
