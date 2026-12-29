use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const KIND: Select<'static> = Select {
    id: "kind",
    label: "Loại truyện",
    options: &[("Tất cả", ""), ("Manhwa", "manhwa"), ("Manga", "manga")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Trạng thái",
    options: &[
        ("Tất cả", ""),
        ("Ongoing", "ongoing"),
        ("Hoàn thành", "completed"),
        ("Hiatus", "hiatus"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        KIND.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Thể loại".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen/")
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let canonical = q.replacen("https://www.lorangeteam.art/", &format!("{SITE}/"), 1);
    let q = canonical.as_str();
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/truyen/"))
        .filter(|s| !s.is_empty())
    {
        let path = format!(
            "truyen/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/truyen?");
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/the-loai/")) {
        let path = format!("the-loai/{}", raw.split('?').next().ok_or(BAD)?);
        work_path(&path, "the-loai/")?;
        url = format!("{SITE}/{path}?");
    } else if !q.is_empty() && q.trim_end_matches('/') != format!("{SITE}/truyen") {
        url.push_str(&format!("search={}&", encode(q.trim())));
    }
    let genre = filter_text(filters, "genre");
    if !genre.is_empty() {
        let form = document(&format!("{SITE}/truyen"))?;
        let option = form
            .select("select[name=genre] option[value]")?
            .into_iter()
            .find(|el| el.text() == genre || el.attr("value").as_deref() == Some(genre))
            .ok_or(UNSUPPORTED)?;
        let slug = option
            .attr("value")
            .filter(|s| !s.is_empty() && s != "novel")
            .ok_or(UNSUPPORTED)?;
        url.push_str(&format!("genre={}&", encode(&slug)));
    }
    for (key, opt) in [("type", KIND), ("status", STATUS)] {
        if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
            url.push_str(&format!("{key}={value}&"));
        }
    }
    let doc = document(&format!("{url}page={n}"))?;
    let mut books = vec![];
    for card in doc.select("a.manga-card")? {
        if field(&card, "h3 + p")?.as_deref() == Some("novel") {
            continue;
        }
        let path = href(&card)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&card, "h3")?.ok_or(BAD)?,
            attr(&card, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a[rel=next]")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut status = None;
    let mut genres = vec![];
    for row in doc.select("*:has(> span + div a.tag-pill), *:has(> span + span)")? {
        let children = row.select(":scope > *")?;
        for pair in children.windows(2) {
            if pair[0].text().contains("Trạng thái") {
                status = Some(pair[1].text());
            }
            if pair[0].text().contains("Thể loại") {
                for a in pair[1].select("a.tag-pill")? {
                    if !genres.contains(&a.text()) {
                        genres.push(a.text());
                    }
                }
            }
        }
    }
    let mut description = None;
    for section in doc.select("section")? {
        if field(&section, "h2")?.is_some_and(|s| s.contains("Nội dung")) {
            description = field(&section, ":scope > p")?;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "main h1")?.ok_or(BAD)?,
        author: None,
        status,
        genres,
        description,
        cover_url: cover(attr(&doc, "main img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for section in doc.select("section")? {
            if !field(&section, "h2")?.is_some_and(|s| s.contains("Danh sách chương")) {
                continue;
            }
            for a in section.select("a[href*='/chuong/']")? {
                chapters.push(chapter(
                    path,
                    &href(&a)?,
                    &field(&a, "span.font-semibold")?.ok_or(BAD)?,
                    None,
                )?);
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "main img[alt^='Page']", &["src"], false)
}
