use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("En Çok Okunan", "views"),
        ("Son Güncellenen", "latest"),
        ("Yeni", "new-manga"),
        ("Popüler", "trending"),
        ("A-Z", "alphabet"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

// WordPress appends dimensions and sometimes an extra .webp to a thumbnail.
// Do not rewrite query strings, arbitrary extensions or directory names.
fn original_art(url: String) -> String {
    let Some((stem, tail)) = url.rsplit_once('-') else {
        return url;
    };
    let Some((size, extensions)) = tail.split_once('.') else {
        return url;
    };
    let Some((width, height)) = size.split_once('x') else {
        return url;
    };
    let mut suffix = extensions.split('.');
    let Some(extension) = suffix.next() else {
        return url;
    };
    if ![width, height]
        .iter()
        .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        || !["jpeg", "jpg", "png", "gif", "webp"]
            .iter()
            .any(|ext| ext.eq_ignore_ascii_case(extension))
        || suffix
            .next()
            .is_some_and(|ext| !ext.eq_ignore_ascii_case("webp"))
        || suffix.next().is_some()
        || stem.contains('?')
    {
        return url;
    }
    format!("{stem}.{extension}")
}

fn poster(node: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(cover(attr(node, selector, "src")?.as_deref()).map(original_art))
}

pub fn catalog(mode: &str, q: &str, _: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let canonical = q.replacen("https://www.xiaoaitoon.org.tr/", &format!("{SITE}/"), 1);
    let url = if canonical.starts_with(&format!("{SITE}/")) {
        let path = local_path(&canonical)?;
        if path.starts_with("manga/") && path != "manga/" {
            let slug = path.split('/').nth(1).ok_or(BAD)?;
            let path = format!("manga/{slug}/");
            validate(&path)?;
            return Ok(one_book(details(&path)?));
        }
        if !matches!(
            path.split('/').next(),
            Some("manga-genre" | "manga-author" | "manga-artist" | "manga")
        ) {
            return Err(DENIED.into());
        }
        format!("{SITE}/{path}")
    } else if !q.is_empty() {
        format!("{SITE}/?s={}&post_type=wp-manga", encode(q.trim()))
    } else {
        let order = if mode == "latest" {
            "latest"
        } else {
            SORT.selected(filters)?.unwrap_or("views")
        };
        format!("{SITE}/manga/?m_orderby={order}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for a in doc.select("a.release-card")? {
        let title = field(&a, ".release-title")?.ok_or(BAD)?;
        if title.ends_with("[Novel]") {
            continue;
        }
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(&path, &title, poster(&a, ".cover img")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    if field(&doc, ".series-format")?.as_deref() == Some("Web Novel") {
        return Err(UNSUPPORTED.into());
    }
    let mut people = vec![];
    for row in doc.select(".series-creator")? {
        if field(&row, ".lbl")?.as_deref() == Some("Yazar/Çizer") {
            people.extend(row.select("a")?.iter().map(|el| el.text()));
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.series-title")?.ok_or(BAD)?,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: field(&doc, ".series-stats .st-item")?,
        genres: doc
            .select(".series-genres a.genre-tag")?
            .iter()
            .map(|a| a.text().trim_start_matches('#').to_owned())
            .collect(),
        description: field(&doc, ".series-summary .summary-text")?,
        cover_url: poster(&doc, ".series-cover img")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        });
    }
    let mut dates = vec![];
    let doc = document(&format!("{SITE}/{path}"))?;
    if field(&doc, ".series-format")?.as_deref() == Some("Web Novel") {
        return Err(UNSUPPORTED.into());
    }
    let mut chapters = vec![];
    for a in doc.select("ul.chapter-list li > a")? {
        if a.select_first(".ch-lock")?.is_some() {
            continue;
        }
        dates.push(attr(&a, "time.ch-date", "datetime")?.unwrap_or_default());
        chapters.push(chapter(
            path,
            &href(&a)?,
            &field(&a, ".ch-name")?.ok_or(BAD)?,
            None,
        )?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    if local_path(&format!("/{id}"))? != id {
        return Err(DENIED.into());
    }
    let doc = document(&format!("{SITE}/{id}"))?;
    if doc
        .select_first("form#loginform, form input[type=password]")?
        .is_some()
        && doc
            .select_first("#pages img.wp-manga-chapter-img")?
            .is_none()
    {
        return Err(DENIED.into());
    }
    let mut pages = vec![];
    for img in doc.select("#pages img.wp-manga-chapter-img")? {
        pages.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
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
    fn cover_rewrites_only_final_wordpress_dimensions() {
        assert_eq!(
            original_art("/art/rain-100x250.JPEG.webp".into()),
            "/art/rain.JPEG"
        );
        for url in [
            "/art/rain-240x.png",
            "/art/12-5x4.jpg/cover.png",
            "/art/rain-20x40.gif?rev=2",
            "/art/rain.jpg?q=-10x20.png",
            "/art/rain-10x20.svg",
        ] {
            assert_eq!(original_art(url.into()), url);
        }
    }
}
