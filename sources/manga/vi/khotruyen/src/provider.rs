use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp theo",
    options: &[
        ("Lượt xem cao", "views_desc"),
        ("Cập nhật mới", "updated_desc"),
        ("Cập nhật cũ", "updated_asc"),
        ("Tên A-Z", "title_asc"),
        ("Tên Z-A", "title_desc"),
        ("Chương mới nhất", "chapter_desc"),
        ("Ít chương trước", "chapter_asc"),
        ("Đánh giá cao", "rating_desc"),
        ("Nhiều lượt đánh giá", "votes_desc"),
    ],
};
const RATING: Select<'static> = Select {
    id: "rating",
    label: "Nội dung",
    options: &[
        ("Manga và Hentai", ""),
        ("Chỉ Manga", "safe"),
        ("Chỉ Hentai", "adult"),
    ],
};

#[derive(Default)]
pub struct Preferences;

impl Profile for Preferences {
    fn fields() -> Vec<Field> {
        vec![choices(
            "content_mode",
            "choice",
            "Nội dung",
            Some("both"),
            &[
                ("both", "Manga và Hentai"),
                ("manga", "Chỉ Manga"),
                ("hentai", "Chỉ Hentai"),
            ],
        )]
    }
}

fn allowed_rating() -> ResultOf<&'static str> {
    match settings::get("content_mode").as_deref() {
        None | Some("both") => Ok(""),
        Some("manga") => Ok("safe"),
        Some("hentai") => Ok("adult"),
        _ => Err(DENIED.into()),
    }
}

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        RATING.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Thể loại".into(),
        },
    ]
}

const API: &str = "https://api.khotruyen.site";

fn card(row: &Value) -> ResultOf<BookItem> {
    if row["type"] != "manga" {
        return Err(UNSUPPORTED.into());
    }
    let path = format!("truyen/{}", required(&row["slug"])?);
    validate(&path)?;
    let src = row["cover"].as_str().map(|s| format!("{API}{s}"));
    book(&path, required(&row["title"])?, src.as_deref())
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen/")) {
        let path = format!(
            "truyen/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{API}/api/stories?filter=manga");
    let requested = RATING.selected(filters)?.unwrap_or_default();
    let rating = match (allowed_rating()?, requested) {
        ("", value) | (value, "") => value,
        (a, b) if a == b => a,
        _ => return Err(DENIED.into()),
    };
    if !rating.is_empty() {
        url.push_str(&format!("&rating={rating}"));
    }
    let sort = match mode {
        "latest" => "updated_desc",
        "popular" => "views_desc",
        _ => SORT.selected(filters)?.unwrap_or("views_desc"),
    };
    url.push_str(&format!("&sort={sort}&page={n}&perPage=20&paginated=1"));
    if !q.trim().is_empty() {
        url.push_str(&format!("&q={}", encode(q.trim())));
    }
    let tags = filter_text(filters, "genres");
    if !tags.is_empty() {
        url.push_str(&format!("&genres={}", encode(tags)));
    }
    let data = json(&url)?;
    let mut books = vec![];
    for row in array(&data["data"])? {
        if row["type"] == "manga" && (rating.is_empty() || row["isAdult"] == (rating == "adult")) {
            books.push(card(row)?);
        }
    }
    let meta = &data["meta"];
    Ok(BookPage {
        books,
        has_next_page: meta["page"].as_u64() < meta["totalPages"].as_u64(),
    })
}

fn story(path: &str, suffix: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("truyen/").ok_or(DENIED)?;
    let row = json(&format!("{API}/api/stories/{slug}{suffix}"))?;
    let rating = allowed_rating()?;
    if !rating.is_empty() && row["isAdult"] != (rating == "adult") {
        return Err(DENIED.into());
    }
    if card(&row)?.key != format!("{SITE}/{path}") {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = story(path, "")?;
    let item = card(&row)?;
    let people = row["contributors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["role"] == "author" || p["role"] == "artist")
        .filter_map(|p| p["name"].as_str())
        .collect::<Vec<_>>();
    let author = if people.is_empty() {
        row["author"].as_str().map(str::to_owned)
    } else {
        Some(people.join(", "))
    };
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author,
        status: row["status"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        genres: row["taxonomies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|tag| tag["group"] == "genre")
            .filter_map(|tag| tag["name"].as_str().map(str::to_owned))
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let v = story(path, "")?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&v["chapters"])?
        .iter()
        .filter(|r| r["mediaType"] == "image")
    {
        let id = required(&row["slug"])?;
        work_path(id, "")?;
        dates.push(
            row["updatedAt"]
                .as_str()
                .map(|s| format!("{}+07:00", s.replace(' ', "T")))
                .unwrap_or_default(),
        );
        chapters.push(chapter(
            path,
            id,
            required(&row["title"])?,
            row["num"].as_f64().map(|n| n as f32),
        )?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication: Publication::titled(required(&v["title"])?),
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let v = story(path, &format!("/chapters/{id}"))?;
    let row = array(&v["chapters"])?
        .iter()
        .find(|r| r["slug"] == id && r["mediaType"] == "image")
        .ok_or(DENIED)?;
    let mut pages = vec![];
    for page in array(&row["pages"])? {
        let url = image(API, required(&page["url"])?)?;
        if origin(&url)? != API {
            return Err(DENIED.into());
        }
        pages.push((page["index"].as_i64().ok_or(BAD)?, url));
    }
    pages.sort_by_key(|(n, _)| *n);
    if pages.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(BAD.into());
    }
    Ok(Images::Direct(
        pages.into_iter().map(|(_, url)| url).collect(),
    ))
}
