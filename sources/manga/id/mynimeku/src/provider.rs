use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("On-Going", "on-going"),
        ("Completed", "completed"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order by",
    options: &[
        ("Popular", "popular"),
        ("A-Z", "az"),
        ("Z-A", "za"),
        ("Modified", "modified"),
        ("Date", "date"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        ORDER.definition(),
        FilterDef::Text {
            id: "types".into(),
            label: "Manga, Manhua, Manhwa, Doujinshi, One-Shot".into(),
        },
        FilterDef::Text {
            id: "genres".into(),
            label: "Genre (pisahkan dengan koma)".into(),
        },
    ]
}

const TYPES: &str = "DOUJINSHI,MANGA,MANHUA,MANHWA,ONE-SHOT";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "komik/")
}

fn query(q: &str, filters: &[FilterValue]) -> ResultOf<String> {
    let mut pieces = vec![];
    if !q.is_empty() {
        pieces.push(format!("j:{}", encode(q).replace('~', "%7E")));
    }
    if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
        pieces.push(format!("s:{status}"));
    }
    pieces.push(format!(
        "o:{}",
        ORDER.selected(filters)?.unwrap_or("popular")
    ));
    let types = filter_text(filters, "types");
    if types.is_empty() {
        pieces.push(format!("t:{TYPES}"));
    } else {
        let mut selected = vec![];
        for tag in types.split(',').map(str::trim) {
            selected.push(
                TYPES
                    .split(',')
                    .find(|s| s.eq_ignore_ascii_case(tag))
                    .ok_or(UNSUPPORTED)?,
            );
        }
        pieces.push(format!("t:{}", selected.join(",")));
    }
    let genres = filter_text(filters, "genres");
    if !genres.is_empty() {
        let doc = document(&format!("{SITE}/full-list/mix/o:popular/"))?;
        let mut names: std::collections::BTreeSet<_> = genres.split(',').map(str::trim).collect();
        let mut ids = vec![];
        for input in doc.select("input[name='mkmix_genre[]']")? {
            let id = input.attr("value").ok_or(BAD)?;
            let name = input.attr("data-label").ok_or(BAD)?;
            if names.remove(name.as_str()) || names.remove(id.as_str()) {
                ids.push(encode(&id).replace('~', "%7E"));
            }
        }
        if !names.is_empty() {
            return Err(UNSUPPORTED.into());
        }
        pieces.push(format!("g:{}", ids.join(",")));
    }
    Ok(pieces.join("~"))
}

fn art(row: &Node, selector: &str) -> ResultOf<Option<String>> {
    Ok(attr(row, selector, "data-lazy-src")?.or(attr(row, selector, "src")?))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/komik/")) {
        let path = format!("komik/{}/", raw.split(['/', '?']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let tail = if n == 1 {
        String::new()
    } else {
        format!("page/{n}/")
    };
    let url = match mode {
        "latest" => format!("{SITE}/latest-komik/{tail}"),
        "popular" => format!("{SITE}/full-list/mix/o:popular~t:{TYPES}/{tail}"),
        _ => format!("{SITE}/full-list/mix/{}/{tail}", query(q, filters)?),
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("article.mynimeku-update-feed__item, article.mynimeku-mix-feed__item")? {
        let a = card.select_first("a[class$=__series-title]")?.ok_or(BAD)?;
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(
            &path,
            &a.text(),
            art(&card, "a[class$=__cover] img")?.as_deref(),
        )?);
    }
    let has_next_page = doc
        .select("a.is-arrow")?
        .iter()
        .any(|a| a.text().contains("Next"));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let title = field(&doc, "h1.komik-series-hero__title")?.ok_or(BAD)?;
    let mut genres: Vec<_> = doc
        .select(".komik-series-taxonomy__terms a")?
        .iter()
        .map(Node::text)
        .collect();
    let mut status = None;
    let mut author = None;
    let mut lines = vec![];
    lines.extend(field(&doc, ".komik-series-entry")?);
    for row in doc.select("table.komik-series-table tr")? {
        let Some(value) = field(&row, "td")? else {
            continue;
        };
        match field(&row, "th")?.as_deref() {
            Some("Author") => author = Some(value),
            Some("Status") => status = Some(value),
            Some("Type") => genres.push(value),
            Some("Japanese" | "English" | "Synonyms")
                if value != title && !lines.contains(&value) =>
            {
                lines.push(value)
            }
            _ => {}
        }
    }
    Ok(BookDetails {
        key,
        title,
        author,
        status,
        genres,
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        cover_url: cover(art(&doc, ".komik-series-hero__cover img")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for row in doc.select("div.komik-series-chapter-row")? {
            let link = row
                .select_first("a.komik-series-chapter-item")?
                .ok_or(BAD)?;
            let name = field(&link, ".komik-series-chapter-item__title")?.ok_or(BAD)?;
            let number = row.attr("data-chapter-number").and_then(|s| s.parse().ok());
            chapters.push(chapter(
                path,
                &href(&link)?,
                name.trim_end_matches(" Bahasa Indonesia"),
                number,
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        id,
        "div.komik-reader-content[data-reader-content] img[src]",
        &["src"],
        false,
    )
}
