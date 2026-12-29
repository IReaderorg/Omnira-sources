use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const COUNTRY: Select<'static> = Select {
    id: "country",
    label: "Quốc gia",
    options: &[
        ("Tất cả", ""),
        ("Nhật Bản", "nhat-ban"),
        ("Trung Quốc", "trung-quoc"),
        ("Hàn Quốc", "han-quoc"),
        ("Việt Nam", "viet-nam"),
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
const ORDERBY: Select<'static> = Select {
    id: "orderby",
    label: "Sắp xếp",
    options: &[
        ("Mới cập nhật", "date"),
        ("Xem nhiều nhất", "views"),
        ("Tiêu đề A-Z", "title"),
        ("Yêu thích nhiều nhất", "favorites"),
    ],
};
const AGE_RATING: Select<'static> = Select {
    id: "age_rating",
    label: "Độ tuổi",
    options: &[
        ("Tất cả", ""),
        ("Không 18+", "non_18"),
        ("18+ (Người lớn)", "is_18"),
    ],
};
const CHAPTERS_RANGE: Select<'static> = Select {
    id: "chapters_range",
    label: "Số chương",
    options: &[
        ("Tất cả", ""),
        ("Một chương (Oneshot)", "one"),
        ("2 - 10 chương", "two_ten"),
        ("11 - 50 chương", "eleven_fifty"),
        ("Nhiều hơn 50 chương", "fifty_plus"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        COUNTRY.definition(),
        STATUS.definition(),
        ORDERBY.definition(),
        AGE_RATING.definition(),
        CHAPTERS_RANGE.definition(),
        FilterDef::Text {
            id: "category".into(),
            label: "Danh mục".into(),
        },
        FilterDef::Text {
            id: "include_genres".into(),
            label: "Thể loại +".into(),
        },
        FilterDef::Text {
            id: "exclude_genres".into(),
            label: "Thể loại −".into(),
        },
    ]
}

const AJAX: &str = "/wp-admin/admin-ajax.php";

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.ends_with(".html")
        || path.split('/').any(|p| p.starts_with("chapter-"))
        || local_path(&format!("/{path}"))? != path
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn label(a: &Node) -> ResultOf<String> {
    a.attr("title")
        .filter(|v| !v.is_empty())
        .or(field(a, "h3")?)
        .or(attr(a, "img", "alt")?)
        .ok_or_else(|| BAD.into())
}

fn thumbnail(a: &Node) -> ResultOf<Option<String>> {
    Ok(attr(a, "img", "src")?.or(attr(a, "img", "data-src")?))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let slug = raw
            .split("/chapter-")
            .next()
            .ok_or(DENIED)?
            .split(['?', '#'])
            .next()
            .ok_or(DENIED)?;
        let path = format!("{}.html", slug.trim_end_matches(".html"));
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    if !q.is_empty() {
        let v = form_query(
            &format!("{SITE}{AJAX}"),
            &format!("action=baka_ajax&type=search_series&q={}", encode(q)),
        )?;
        if v["success"] != true {
            return Err(BAD.into());
        }
        if let Some(hits) = v["data"]["series"].as_array() {
            for item in hits {
                let path = local_path(required(&item["url"])?)?;
                validate(&path)?;
                books.push(book(
                    &path,
                    required(&item["title"])?,
                    item["thumbnail"].as_str(),
                )?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let suffix = if n > 1 {
        format!("/page/{n}")
    } else {
        String::new()
    };
    let url = match mode {
        "popular" => format!("{SITE}/xem-nhieu-nhat{suffix}"),
        "latest" => format!("{SITE}/moi-cap-nhat{suffix}"),
        _ => {
            let mut params = Vec::new();
            for filter in [COUNTRY, STATUS, ORDERBY, AGE_RATING, CHAPTERS_RANGE] {
                let value = filter
                    .selected(filters)?
                    .unwrap_or(if filter.id == "orderby" { "date" } else { "" });
                if !value.is_empty() {
                    params.push(format!("{}={}", filter.id, encode(value)));
                }
            }
            let category = filter_text(filters, "category");
            if !category.is_empty() {
                params.push(format!("category={}", encode(category)));
            }
            for id in ["include_genres", "exclude_genres"] {
                for slug in filter_text(filters, id)
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    params.push(format!("{id}%5B%5D={}", encode(slug)));
                }
            }
            format!("{SITE}/advanced-search{suffix}?{}", params.join("&"))
        }
    };
    let doc = document(&url)?;
    let mut seen = std::collections::BTreeSet::new();
    for a in doc.select("main div.comic-card > a[href]")? {
        let path = href(&a)?;
        validate(&path)?;
        if seen.insert(path.clone()) {
            books.push(book(&path, &label(&a)?, thumbnail(&a)?.as_deref())?);
        }
    }
    Ok(BookPage {
        has_next_page: !books.is_empty(),
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let poster = "#ratingModalCover, #series-thumbnail img";
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        author: field(&doc, "span:has(i[title='Tác Giả']) > span")?
            .or(field(&doc, "span:has(i[title='Tác Giả'])")?),
        description: field(&doc, "#synopsisText")?,
        status: field(&doc, "span:has(i[title='Trạng thái'])")?,
        genres: doc
            .select("#genres-tags-container a[href]")?
            .iter()
            .map(|a| a.text())
            .collect(),
        cover_url: cover(
            attr(&doc, poster, "src")?
                .or(attr(&doc, poster, "data-src")?)
                .as_deref(),
        ),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let parent = attr(&doc, "input#post_manga_id", "value")?.ok_or(BAD)?;
    let params = format!(
        "action=baka_ajax&type=load_chapters_paginated&parent_id={}&page={n}&order=newest_first&per_page=16",
        decimal(&parent)?
    );
    let data = form_query(&format!("{SITE}{AJAX}"), &params)?;
    if data["success"] != true {
        return Err(BAD.into());
    }
    let data = &data["data"];
    let links = Node::parse(data["html"].as_str().ok_or(BAD)?)?;
    let mut chapters = vec![];
    for a in links.select("div.comic-card > a[href]")? {
        let id = href(&a)?;
        if !id.starts_with(&format!("{}/chapter-", path.trim_end_matches(".html"))) {
            return Err(DENIED.into());
        }
        chapters.push(chapter(path, &id, &label(&a)?, None)?);
    }
    let pager = Node::parse(data["pagination"].as_str().unwrap_or(""))?;
    let has_next_page = pager.select("[data-page]")?.iter().any(|a| {
        a.attr("data-page")
            .and_then(|s| s.parse::<u32>().ok())
            .is_some_and(|v| v > n)
    });
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut imgs = doc.select("main.webtoon-mode img.page-image")?;
    if imgs.is_empty() {
        imgs = doc.select("#webtoonContainer img")?;
    }
    let mut urls = vec![];
    for img in imgs {
        if let Some(src) = img
            .attr("src")
            .filter(|s| !s.trim().is_empty())
            .or_else(|| img.attr("data-src"))
        {
            urls.push(image(SITE, &src)?);
        }
    }
    Ok(Images::Direct(urls))
}
