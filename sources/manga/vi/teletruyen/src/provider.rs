use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "Thể loại".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if matches!(
        path,
        "danh-sach" | "tim-kiem-nang-cao" | "the-loai" | "random"
    ) {
        return Err(DENIED.into());
    }
    work_path(path, "")
}

fn genre_url(name: &str) -> ResultOf<String> {
    for a in document(&format!("{SITE}/"))?.select("a[href*='/the-loai/']")? {
        if a.text() == name {
            let path = href(&a)?;
            work_path(&path, "the-loai/")?;
            return Ok(path);
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let path = raw.split('/').next().ok_or(BAD)?;
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let genre = filter_text(filters, "genre");
    let section = match mode {
        "popular" => "danh-sach/xem-nhieu?".to_owned(),
        "latest" => "danh-sach/truyen-moi-cap-nhat?".to_owned(),
        _ if !q.is_empty() => format!(
            "tim-kiem-nang-cao?keyword={}&",
            encode_query_component(q).replace("%20", "+")
        ),
        _ if !genre.is_empty() => format!("{}?", genre_url(genre)?),
        _ => "tim-kiem-nang-cao?".into(),
    };
    let doc = document(&format!("{SITE}/{section}page={n}"))?;
    let mut books = vec![];
    for card in doc.select(".comic-item")? {
        for link in card.select("a[href]")? {
            if link.select_first("h3.comic-title")?.is_none() {
                continue;
            }
            let path = href(&link)?.trim_end_matches('/').to_string();
            validate(&path)?;
            let src = attr(&card, "img", "data-src")?.or(attr(&card, "img", "src")?);
            books.push(book(&path, &link.text(), src.as_deref())?);
            break;
        }
    }
    let more = doc
        .select_first(&format!("a[href*='page={}']", n + 1))?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut genres = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for a in doc.select(".comic-info a[href*='/the-loai/']")? {
        if seen.insert(a.attr("href")) {
            genres.push(a.text());
        }
    }
    let src = attr(&doc, ".col-sm-4 > img", "data-src")?.or(attr(&doc, ".col-sm-4 > img", "src")?);
    let mut status = None;
    for row in doc.select(".comic-intro-text")? {
        if field(&row, "strong")?.is_some_and(|s| s.starts_with("Tình trạng:")) {
            status = field(&row, "strong + span")?;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h2.info-title")?.ok_or(BAD)?,
        status,
        genres,
        cover_url: cover(src.as_deref()),
        author: field(&doc, "a[href*='/tac-gia/']")?,
        description: field(&doc, "div.hide-long-text")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for link in doc.select("table tr a[href*='/chuong-']")? {
            let route = href(&link)?;
            let id = route.strip_prefix(&format!("{path}/")).ok_or(DENIED)?;
            let label = link.text();
            let mut words = label.split_whitespace();
            if words.any(|w| w.eq_ignore_ascii_case("Chap"))
                && let Some(raw) = words.next()
                && let Ok(number) = raw.parse::<f32>()
            {
                chapters.push(chapter(path, id, &format!("Chap {raw}"), Some(number))?);
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        &format!("{path}/{id}"),
        "#view-chapter img[data-src]",
        &["data-src"],
        false,
    )
}
