use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genres",
    options: &[
        ("TOP", ""),
        ("バトル", "1"),
        ("ファンタジー", "2"),
        ("学園・スポーツ", "3"),
        ("ラブコメ", "4"),
        ("コメディ・ギャグ", "6"),
        ("ミステリー・ホラー", "7"),
        ("その他", "8"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if local_path(path)? == path && path.contains('/') {
        return Ok(());
    }
    Err(DENIED.into())
}

fn cards(doc: &Node, selector: &str, has_next_page: bool) -> ResultOf<BookPage> {
    let mut books = vec![];
    for item in doc.select(selector)? {
        let path = href(&item.select_first("a")?.ok_or(BAD)?)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&item, ".series-title")?.ok_or(BAD)?,
            attr(&item, ".cover-image", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn next_key(header: &str) -> ResultOf<&str> {
    let key = header
        .split_once('?')
        .and_then(|(_, args)| args.split('&').find_map(|arg| arg.strip_prefix("key=")))
        .ok_or(BAD)?;
    if key.is_empty()
        || key.len() > 512
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._~-+%=".contains(&b))
    {
        return Err(BAD.into());
    }
    Ok(key)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "latest" {
        let doc = document(&format!("{SITE}/categories/general/recent?page={n}"))?;
        return cards(
            &doc,
            "section.series-contents",
            doc.select_first(".button-next")?.is_some(),
        );
    }
    if !q.is_empty() {
        if n > 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let doc = document(&format!(
            "{SITE}/search?query={}",
            encode_query_component(q)
        ))?;
        return cards(&doc, "#search-series section.series-contents", false);
    }
    if n > 8 {
        return Err(LIMIT.into());
    }
    let mut base = format!("{SITE}/api/media/series_list?type=popular");
    if mode == "search"
        && let Some(genre) = GENRE.selected(filters)?.filter(|s| !s.is_empty())
    {
        base.push_str(&format!("&category={genre}"));
    }
    // The ABI is stateless. Replay only the paging keys of this category,
    // never the authority or any additional fields from the response link.
    let mut url = base.clone();
    let mut seen = std::collections::BTreeSet::new();
    for page in 1..=n {
        let (doc, header) = document_header(&url, "Tky-Link-Rel-Next")?;
        let key = header.as_deref().map(next_key).transpose()?;
        if page == n {
            return cards(&doc, "section.series-contents", key.is_some());
        }
        let Some(key) = key else {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        };
        if !seen.insert(key.to_owned()) {
            return Err(BAD.into());
        }
        url = format!("{base}&key={key}");
    }
    Err(BAD.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    Ok(BookDetails {
        key,
        title: field(&doc, ".series-title")?.ok_or(BAD)?,
        author: field(&doc, ".user-name")?,
        description: field(&doc, ".series-description")?,
        cover_url: cover(attr(&doc, ".cover-image", "src")?.as_deref()),
        status: None,
        genres: doc
            .select(".series-category")?
            .iter()
            .map(Node::text)
            .collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for row in doc.select("#episode-list > li")?.iter().rev() {
            let route = href(&row.select_first("a.episode-content")?.ok_or(BAD)?)?;
            chapters.push(chapter(
                path,
                &route,
                &field(row, ".episode-title")?.ok_or(BAD)?,
                None,
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".js-page-image", &["src"], false)
}
