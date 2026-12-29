use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "series/")
}

fn genre(label: &str) -> ResultOf<String> {
    if label.is_empty() {
        return Ok(String::new());
    }
    let options = xhr_json(&format!(
        "{SITE}/wp-json/wp/v2/genre?per_page=100&orderby=count&order=desc&_fields=name%2Cslug"
    ))?;
    for row in array(&options)? {
        let slug = required(&row["slug"])?;
        if slug == label || required(&row["name"])?.eq_ignore_ascii_case(label) {
            work_path(slug, "")?;
            return Ok(encode(slug));
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(page) = linked_series(q, &[SITE], "series/", ".breadcrumb a[href*='/series/']")? {
        return Ok(page);
    }
    let tag = genre(filter_text(filters, "genre"))?;
    let suffix = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let mut selector = "article.komik-card:not(.native-ad-slot)";
    let url = if mode == "popular" {
        format!("{SITE}/komik-terpopuler/{suffix}")
    } else if !q.is_empty() {
        let mut url = format!("{SITE}/?s={}", encode(q));
        if !tag.is_empty() {
            url.push_str(&format!("&genre={tag}"));
        }
        if n > 1 {
            url.push_str(&format!("&paged={n}"));
        }
        url
    } else if !tag.is_empty() {
        format!("{SITE}/genre/{tag}/{suffix}")
    } else {
        selector = "#lin-update-terbaru ~ .komik-grid article.komik-card:not(.native-ad-slot)";
        let mut url = format!("{SITE}/{suffix}");
        if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("?status={status}"));
        }
        url
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for row in doc.select(selector)? {
        let link = row.select_first("h3.card-title a")?.ok_or(BAD)?;
        let id = href(&link)?;
        validate(&id)?;
        books.push(book(
            &id,
            &link.text(),
            attr(&row, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a.next.page-numbers")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut status = None;
    let mut genres: Vec<_> = doc
        .select(".genre-list a.genre-tag")?
        .iter()
        .map(Node::text)
        .collect();
    let mut lines: Vec<_> = doc
        .select("#lin-sinopsis p")?
        .iter()
        .map(Node::text)
        .filter(|s| {
            !s.contains("adalah komik yang bisa kamu baca online")
                && s != "Pilih chapter dari daftar di bawah untuk mulai membaca."
        })
        .collect();
    for row in doc.select(".meta-item")? {
        let text = row.text();
        let Some((name, raw)) = text.split_once(':') else {
            continue;
        };
        let value = raw.trim();
        if value.is_empty() || value == "-" {
            continue;
        }
        match name.trim() {
            "Author" => author = Some(value.into()),
            "Status" => status = Some(value.into()),
            "Type" => genres.push(value.into()),
            "Alternatif" => lines.push(value.into()),
            _ => {}
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        author,
        status,
        genres,
        cover_url: cover(attr(&doc, ".series-thumb > img", "src")?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for row in doc.select("#chapter-grid-container .chapter-row[data-num]")? {
            let mut title = field(&row, ".chap-num")?.ok_or(BAD)?;
            if let Some(subtitle) = field(&row, ".chap-title")? {
                title.push_str(&format!(" - {subtitle}"));
            }
            let id = href(&row.select_first("a.chapter-link")?.ok_or(BAD)?)?;
            let mut item = chapter(
                path,
                &id,
                &title,
                row.attr("data-num").and_then(|s| s.parse().ok()),
            )?;
            item.date_upload = row
                .attr("data-date")
                .and_then(|s| s.parse::<i64>().ok())
                .and_then(|t| t.checked_mul(1000));
            chapters.push(item);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".chapter-content img.chapter-img", &["src"], false)
}
