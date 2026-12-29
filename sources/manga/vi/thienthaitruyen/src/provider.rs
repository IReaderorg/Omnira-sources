use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Trạng thái",
    options: &[
        ("All", "all"),
        ("Hoàn thành", "completed"),
        ("Đang ra", "ongoing"),
        ("Đang chờ xử lý", "pending"),
        ("Cập nhật gần đây", "latest"),
        ("Xếp hạng", "rating"),
        ("Số lượng đánh dấu", "bookmark"),
        ("Tên (A-Z)", "name_asc"),
        ("Tên (Z-A)", "name_desc"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp theo",
    options: &[
        ("Cập nhật gần đây", "latest"),
        ("Xếp hạng", "rating"),
        ("Số lượng đánh dấu", "bookmark"),
        ("Tên (A-Z)", "name_asc"),
        ("Tên (Z-A)", "name_desc"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Thể loại".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-tranh/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen-tranh/")) {
        let path = format!(
            "truyen-tranh/{}",
            raw.split(['/', '?']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/tim-kiem-nang-cao?");
    if !q.is_empty() {
        url.push_str(&format!("name={}&", encode(q)));
    }
    let genres = filter_text(filters, "genres");
    if !genres.is_empty() {
        let doc = document(&format!("{SITE}/tim-kiem-nang-cao"))?;
        let options = doc.select("#genres-filter input[name='genres[]'][value]")?;
        for term in genres.split(',').map(str::trim) {
            if !options
                .iter()
                .any(|el| el.attr("value").as_deref() == Some(term))
            {
                return Err(UNSUPPORTED.into());
            }
            url.push_str(&format!("genres%5B%5D={}&", encode(term)));
        }
    }
    let status = STATUS.selected(filters)?.unwrap_or("all");
    let sort = if mode == "popular" {
        "rating"
    } else {
        SORT.selected(filters)?.unwrap_or("latest")
    };
    url.push_str(&format!("status={status}&sort={sort}&page={n}"));
    let doc = document(&url)?;
    let mut rows = doc.select(
        "*:has(> form#filters-container) + * a[href*='/truyen-tranh/']:has(span.line-clamp-2)",
    )?;
    if rows.is_empty() {
        rows = doc.select("a[href*='/truyen-tranh/']:has(span.line-clamp-2):has(img[src])")?;
    }
    let mut books = vec![];
    for a in rows {
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&a, "span.line-clamp-2")?.ok_or(BAD)?,
            attr(&a, "img[src]", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select("a[href*='page=']")?
            .iter()
            .any(|a| a.text().contains("Sau")),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut status = None;
    let mut genres = vec![];
    for group in doc.select("*:has(> p + *), *:has(> h3 + *)")? {
        let children = group.select(":scope > *")?;
        for pair in children.windows(2) {
            match pair[0].text().as_str() {
                "Tác giả" => author = Some(pair[1].text()),
                "Trạng thái" => status = Some(pair[1].text()),
                "Thể loại" => {
                    for a in pair[1].select("a[href*='/the-loai/']")? {
                        let name = a.text();
                        if !genres.contains(&name) {
                            genres.push(name);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        author,
        status,
        genres,
        description: field(&doc, "p.comic-content")?,
        cover_url: cover(attr(&doc, "img[alt='poster']", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(
        path,
        n,
        "div.chapter-items > a.flex.justify-between.items-center.w-full[href]",
        |a| Ok(field(a, "p.text-sm.text-white.font-medium")?.unwrap_or_else(|| a.text())),
    )
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut imgs = doc.select("div.w-full.mx-auto.center img:not([title='banner'])")?;
    if imgs.is_empty() {
        imgs = doc.select("div.center img:not([title='banner'])")?;
    }
    let mut urls = vec![];
    for img in imgs {
        if let Some(src) = img
            .attr("src")
            .filter(|s| !s.trim().is_empty() && !s.contains("/banner/"))
        {
            urls.push(image(SITE, &src)?);
        }
    }
    Ok(Images::Direct(urls))
}
