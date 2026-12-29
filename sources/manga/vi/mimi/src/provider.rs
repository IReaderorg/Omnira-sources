use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sắp xếp",
    options: &[
        ("Mặc định", ""),
        ("Mới", "updated_at"),
        ("Likes", "likes"),
        ("Views", "views"),
        ("Lưu", "follows"),
        ("Tên", "title"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        FilterDef::Text {
            id: "parody".into(),
            label: "Parody".into(),
        },
        FilterDef::Text {
            id: "character".into(),
            label: "Nhân vật".into(),
        },
        FilterDef::Text {
            id: "author".into(),
            label: "ID Tác giả".into(),
        },
        FilterDef::Text {
            id: "genre".into(),
            label: "Thể loại".into(),
        },
        FilterDef::Text {
            id: "exclude_genre".into(),
            label: "Loại trừ".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("manga/").ok_or(DENIED)?).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let base = format!("{SITE}/api/manga");
    let url = if matches!(mode, "popular" | "latest") {
        let sort = if mode == "popular" {
            "views"
        } else {
            "updated_at"
        };
        format!("{base}?sort={sort}&exclude_genre=196&page={n}&page_size=45")
    } else {
        let mut args = vec![];
        for name in ["parody", "character", "author"] {
            let value = filter_text(filters, name);
            if !value.is_empty() {
                if name == "author" {
                    decimal(value)?;
                }
                args.push(format!("{name}={}", encode(value)));
            }
        }
        for name in ["genre", "exclude_genre"] {
            for id in filter_text(filters, name)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                args.push(format!("{name}={}", decimal(id)?));
            }
        }
        let path = if !args.is_empty() {
            "/advanced-search"
        } else if let Some(sort) = SORT.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("sort={sort}"));
            ""
        } else {
            "/search"
        };
        args.push(format!("page={n}&page_size=24"));
        if !q.trim().is_empty() {
            args.push(format!("title={}", encode(q)));
        }
        format!("{base}{path}?{}", args.join("&"))
    };
    let v = json(&url)?;
    let mut books = vec![];
    for row in array(&v["items"])? {
        let path = format!("manga/{}", row["id"].as_u64().ok_or(BAD)?);
        books.push(book(
            &path,
            required(&row["title"])?,
            row["cover_url"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: v["has_next"] == true,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let v = json(&format!("{SITE}/api/{path}"))?;
    let tags = |key: &str| {
        v[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tag| tag["name"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let authors = tags("authors");
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&v["title"])?.into(),
        genres: tags("genres"),
        description: v["description"].as_str().map(str::to_owned),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: None,
        cover_url: cover(v["cover_url"].as_str()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = json(&format!("{SITE}/api/{path}/chapters"))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data)? {
        let id = row["id"].as_u64().ok_or(BAD)?.to_string();
        let order = row["order"].as_i64().unwrap_or_default();
        let title = required(&row["title"])
            .map(str::to_owned)
            .unwrap_or_else(|_| format!("Chapter {order}"));
        dates.push(
            row["created_at"]
                .as_str()
                .map(|s| format!("{s}+07:00"))
                .unwrap_or_default(),
        );
        chapters.push(chapter(path, &id, &title, Some(order as f32))?);
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let data = json(&format!("{SITE}/api/chapters/{id}"))?;
    Ok(Images::Direct(
        array(&data["pages"])?
            .iter()
            .map(|row| image(SITE, required(&row["image_url"])?))
            .collect::<ResultOf<_>>()?,
    ))
}
