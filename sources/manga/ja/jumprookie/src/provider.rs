use crate::{SITE, reader::*};
use omnira_source_sdk::host::utilities::join;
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

fn link(base: &str, node: &Node) -> ResultOf<String> {
    let raw = node
        .attr("href")
        .filter(|v| !v.trim().is_empty())
        .ok_or(BAD)?;
    local_path(&join(base, raw.trim())?)
}

fn poster(base: &str, node: &Node) -> ResultOf<Option<String>> {
    Ok(attr(node, ".cover-image", "src")?
        .filter(|v| !v.trim().is_empty())
        .and_then(|v| join(base, v.trim()).ok()))
}

fn cards(base: &str, doc: &Node, selector: &str, has_next_page: bool) -> ResultOf<BookPage> {
    let mut books = vec![];
    for item in doc.select(selector)? {
        let path = link(base, &item.select_first("a")?.ok_or(BAD)?)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&item, ".series-title")?.ok_or(BAD)?,
            poster(base, &item)?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn next_key(header: &str) -> ResultOf<&str> {
    let (_, args) = header.split_once('?').ok_or(BAD)?;
    let mut keys = args
        .split('#')
        .next()
        .ok_or(BAD)?
        .split('&')
        .filter_map(|arg| arg.strip_prefix("key="));
    let key = keys.next().ok_or(BAD)?;
    if keys.next().is_some() {
        return Err(BAD.into());
    }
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
        let url = format!("{SITE}/categories/general/recent?page={n}");
        let doc = document(&url)?;
        return cards(
            &url,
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
        let url = format!("{SITE}/search?query={}", encode_query_component(q));
        let doc = document(&url)?;
        return cards(&url, &doc, "#search-series section.series-contents", false);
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
    let mut seen = std::collections::BTreeSet::<String>::new();
    for page in 1..=n {
        let (doc, header) = document_header(&url, "Tky-Link-Rel-Next")?;
        let key = header.as_deref().map(next_key).transpose()?;
        if page == n {
            let more = key.is_some_and(|k| n < 8 && !seen.contains(k));
            return cards(&url, &doc, "section.series-contents", more);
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
    let art = poster(&key, &doc)?;
    Ok(BookDetails {
        key,
        title: field(&doc, ".series-title")?.ok_or(BAD)?,
        author: field(&doc, ".user-name")?,
        description: field(&doc, ".series-description")?,
        cover_url: cover(art.as_deref()),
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
        let url = format!("{SITE}/{path}");
        let doc = document(&url)?;
        for row in doc.select("#episode-list > li")?.iter().rev() {
            let route = link(&url, &row.select_first("a.episode-content")?.ok_or(BAD)?)?;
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
    if local_path(&format!("/{id}"))? != id {
        return Err(DENIED.into());
    }
    let url = format!("{SITE}/{id}");
    let mut pages = Vec::new();
    for img in document(&url)?.select(".js-page-image")? {
        let raw = img
            .attr("src")
            .filter(|v| !v.trim().is_empty())
            .ok_or(BAD)?;
        pages.push(join(&url, raw.trim())?);
    }
    if pages.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(pages))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_is_scoped_to_one_parameter() {
        assert_eq!(
            next_key("?type=popular&key=a%2Fb#top").as_deref(),
            Ok("a%2Fb")
        );
        assert!(next_key("?key=a&key=b").is_err());
        assert!(next_key("?key=").is_err());
    }
}
