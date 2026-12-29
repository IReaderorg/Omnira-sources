use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutkan",
    options: &[
        ("Latest Update", "latest_update"),
        ("Populer", "popular"),
        ("New Series", "new_series"),
        ("Rating", "rating"),
        ("A-Z", "az"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All Status", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
        ("Cancelled", "cancelled"),
    ],
};
const FORMAT: Select<'static> = Select {
    id: "format",
    label: "Format",
    options: &[
        ("All Format", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
        ("Lainnya", "other"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Type",
    options: &[
        ("All Type", "all"),
        ("Mirror", "mirror"),
        ("Project", "project"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        FORMAT.definition(),
        TYPE.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Genres (pisahkan dengan koma)".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn saved(path: &str) -> ResultOf<String> {
    work_path(path, "komik/")?;
    let slug = path
        .strip_prefix("komik/")
        .ok_or(DENIED)?
        .trim_end_matches('/');
    Ok(format!("manga/{slug}/"))
}

fn load(path: &str) -> ResultOf<Node> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?;
    document(&format!("{SITE}/komik/{slug}"))
}

fn genres(url: &mut String, labels: &str) -> ResultOf<()> {
    if labels.is_empty() {
        return Ok(());
    }
    let doc = document(&format!("{SITE}/komik/"))?;
    let mut names: std::collections::BTreeSet<_> = labels.split(',').map(str::trim).collect();
    for item in doc.select(".browse-genre-option")? {
        let Some(slug) = attr(&item, "input[name]", "value")? else {
            continue;
        };
        if names.remove(item.text().trim()) || names.remove(slug.as_str()) {
            url.push_str(&format!("&browse_genres%5B%5D={}", encode(&slug)));
        }
    }
    if !names.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let mut path = local_path(raw)?;
        if path.starts_with("baca/") {
            work_path(&path, "baca/")?;
            let doc = document(&format!("{SITE}/{path}"))?;
            path = href(&doc.select_first("a.reader-return-series")?.ok_or(BAD)?)?;
        }
        return Ok(one_book(details(&saved(&path)?)?));
    }
    let order = match mode {
        "popular" => "popular",
        "latest" => "latest_update",
        _ => SORT.selected(filters)?.unwrap_or("latest_update"),
    };
    let mut url = format!(
        "{SITE}/komik/?browse_page={n}&browse_search={}&browse_sort={order}",
        encode(q)
    );
    if mode == "search" {
        let status = STATUS.selected(filters)?.unwrap_or("");
        let format = FORMAT.selected(filters)?.unwrap_or("");
        let kind = TYPE.selected(filters)?.unwrap_or("all");
        url.push_str(&format!(
            "&browse_status={status}&browse_format={format}&browse_type={kind}"
        ));
        genres(&mut url, filter_text(filters, "genres"))?;
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("article.series-card > a")? {
        let path = saved(&href(&card)?)?;
        books.push(book(
            &path,
            &field(&card, ".card-title")?.ok_or(BAD)?,
            attr(&card, ".cover-wrap img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a.next.page-numbers")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = load(path)?;
    let mut genres = vec![];
    genres.extend(field(&doc, ".series-type-badge")?);
    genres.extend(doc.select(".series-modal-genres a")?.iter().map(Node::text));
    let mut author = None;
    let mut status = None;
    let mut lines = vec![];
    lines.extend(field(&doc, ".series-synopsis-full")?);
    lines.extend(field(&doc, ".series-alternative-title")?);
    for (name, value) in doc
        .select(".series-info-modal span:has(+ strong)")?
        .iter()
        .zip(doc.select(".series-info-modal span + strong")?)
    {
        match name.text().trim_end_matches(':').trim() {
            "Author" => author = Some(value.text()),
            "Status" => status = Some(value.text()),
            "Tahun rilis" => lines.push(value.text()),
            _ => {}
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "h1.series-detail-title")?.ok_or(BAD)?,
        author,
        status,
        genres,
        cover_url: cover(attr(&doc, ".series-detail-poster img", "src")?.as_deref()),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        for link in load(path)?.select("a.series-chapter-row")? {
            if link.select_first(".chapter-lock-icon")?.is_some() {
                continue;
            }
            let raw = href(&link)?;
            work_path(&raw, "baca/")?;
            let id = format!(
                "{}/",
                raw.strip_prefix("baca/").ok_or(BAD)?.trim_end_matches('/')
            );
            let label = field(&link, ".series-chapter-name strong")?.ok_or(BAD)?;
            let mut row = chapter(path, &id, &label, None)?;
            row.date_upload = link
                .attr("data-date")
                .and_then(|s| s.parse::<i64>().ok())
                .and_then(|t| t.checked_mul(1000));
            chapters.push(row);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        &format!("baca/{id}"),
        "#comic-reader-content img[data-reader-src]",
        &["data-reader-src"],
        false,
    )
}
