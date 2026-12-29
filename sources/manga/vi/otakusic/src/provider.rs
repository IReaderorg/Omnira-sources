use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Mới cập nhật", "updated"),
        ("Lượt xem", "views"),
        ("Tên A-Z", "name"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Trạng thái",
    options: &[
        ("Tất cả", ""),
        ("Đang tiến hành", "ongoing"),
        ("Đã hoàn thành", "completed"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "category".into(),
            label: "Thể loại".into(),
        },
    ]
}

const CDN: &str = "https://img.otakusic.com";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "chi-tiet/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q
        .strip_prefix(&format!("{SITE}/chi-tiet/"))
        .or_else(|| q.strip_prefix(&format!("{SITE}/doc-truyen/")))
    {
        let path = format!(
            "chi-tiet/{}",
            link.split(['/', '?', '#']).next().ok_or(BAD)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/tim-kiem?page={n}");
    if !q.is_empty() {
        url.push_str(&format!("&q={}", encode(q)));
    }
    if let Some(status) = STATUS.selected(filters)?.filter(|s| !s.is_empty()) {
        url.push_str(&format!("&status={status}"));
    }
    let category = filter_text(filters, "category");
    if !category.is_empty() {
        url.push_str(&format!("&category={}", encode(category)));
    }
    let sort = match mode {
        "popular" => "views",
        "latest" => "updated",
        _ => SORT.selected(filters)?.unwrap_or("updated"),
    };
    let doc = document(&format!("{url}&sort={sort}"))?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for a in doc.select("a[href*='/chi-tiet/']")? {
        let Some(img) = a.select_first("img")? else {
            continue;
        };
        let Some(title) = img
            .attr("alt")
            .filter(|s| !s.is_empty())
            .or_else(|| img.attr("title"))
        else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        if seen.insert(path.clone()) {
            books.push(book(&path, &title, img.attr("src").as_deref())?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select("a.pagination-btn")?
            .iter()
            .any(|a| a.text().contains("Sau")),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let status = if doc.select_first("a[href*='status=ongoing']")?.is_some() {
        Some("ongoing".into())
    } else if doc.select_first("a[href*='status=completed']")?.is_some() {
        Some("completed".into())
    } else {
        None
    };
    let mut author = None;
    for node in doc.select("*:has(> h2)")? {
        if field(&node, "h2")?.is_some_and(|s| s.contains("Tác giả")) {
            let people = node
                .select("h2 + div a, h2 ~ a")?
                .iter()
                .map(|a| a.text())
                .collect::<Vec<_>>();
            if !people.is_empty() {
                author = Some(people.join(", "));
            }
            break;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        author,
        status,
        description: field(&doc, "#description")?,
        cover_url: cover(attr(&doc, "img[alt]", "src")?.as_deref()),
        genres: doc
            .select("div.flex.flex-wrap.gap-2 a")?
            .iter()
            .map(|a| a.text())
            .collect(),
    })
}

fn index(path: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("chi-tiet/").ok_or(DENIED)?;
    xhr_json(&format!("{SITE}/api/v1/manga/chapters/{slug}"))
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = index(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["data"])?
        .iter()
        .filter(|r| r["status"] != "inactive")
    {
        let original = required(&row["chapter_original_slug"])?;
        let slug = required(&row["chapter_slug"])?;
        work_path(original, "")?;
        work_path(slug, "")?;
        let name = match &row["chapter_name"] {
            Value::String(s) => s.to_string(),
            Value::Number(num) => num.to_string(),
            _ => return Err(BAD.into()),
        };
        dates.push(
            row["public_at"]
                .as_str()
                .or_else(|| row["updated_at"].as_str())
                .map(|s| format!("{}+07:00", s.replace(' ', "T")))
                .unwrap_or_default(),
        );
        chapters.push(chapter(
            path,
            &format!("{original}/{slug}"),
            &format!("Chương {name}"),
            name.parse().ok(),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = index(path)?;
    let (original, slug) = id.split_once('/').ok_or(DENIED)?;
    let row = array(&data["data"])?
        .iter()
        .find(|r| {
            r["chapter_original_slug"] == original
                && r["chapter_slug"] == slug
                && r["status"] != "inactive"
        })
        .ok_or(DENIED)?;
    let api = required(&row["api_url"])?;
    if api.starts_with("https://") {
        let v = json(api)?;
        let item = &v["data"]["item"];
        let base = required(&v["data"]["domain_cdn"])?;
        let dir = required(&item["chapter_path"])?;
        let mut pages = vec![];
        for img in array(&item["chapter_image"])? {
            let src = format!("{base}/{dir}/{}", required(&img["image_file"])?);
            pages.push((img["image_page"].as_u64().ok_or(BAD)?, image(SITE, &src)?));
        }
        pages.sort_by_key(|(n, _)| *n);
        return Ok(Images::Direct(
            pages.into_iter().map(|(_, url)| url).collect(),
        ));
    }
    let series = path.strip_prefix("chi-tiet/").ok_or(DENIED)?;
    let files: Vec<String> = serde_json::from_str(api).map_err(|_| BAD)?;
    let mut urls = vec![];
    for file in files {
        work_path(&file, "")?;
        urls.push(image(
            CDN,
            &format!("manga/uploads/chapter/{series}/{original}/{file}"),
        )?);
    }
    Ok(Images::Direct(urls))
}
