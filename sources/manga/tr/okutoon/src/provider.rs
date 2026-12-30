use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sıralama",
    options: &[
        ("En popüler", "popular"),
        ("En yeni", "newest"),
        ("Son güncellenen", "updated"),
        ("En yüksek puan", "rating"),
        ("A-Z", "az"),
    ],
};
const PERIOD: Select<'static> = Select {
    id: "period",
    label: "Popülerlik dönemi",
    options: &[
        ("Bugün", "daily"),
        ("Haftalık", "weekly"),
        ("Aylık", "monthly"),
        ("Tüm zamanlar", "all_time"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Her durum", ""),
        ("Devam ediyor", "ongoing"),
        ("Tamamlandı", "completed"),
        ("Ara verildi", "hiatus"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tip",
    options: &[("Tümü", ""), ("Manga", "manga"), ("Webtoon", "webtoon")],
};
const ONE_SHOT: Select<'static> = Select {
    id: "one_shot",
    label: "One-shot",
    options: &[("Hayır", ""), ("Evet", "1")],
};
const DOUJINSHI: Select<'static> = Select {
    id: "doujinshi",
    label: "Doujinshi",
    options: &[("Hayır", ""), ("Evet", "1")],
};
const HIDE_AI: Select<'static> = Select {
    id: "hide_ai",
    label: "AI çevirilerini gizle",
    options: &[("Hayır", ""), ("Evet", "1")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        PERIOD.definition(),
        STATUS.definition(),
        TYPE.definition(),
        ONE_SHOT.definition(),
        DOUJINSHI.definition(),
        HIDE_AI.definition(),
        FilterDef::Text {
            id: "min_chapters".into(),
            label: "En az bölüm".into(),
        },
        FilterDef::Text {
            id: "max_chapters".into(),
            label: "En fazla bölüm".into(),
        },
        FilterDef::Text {
            id: "categories".into(),
            label: "Türler".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path == "tur" {
        return Err(DENIED.into());
    }
    work_path(path, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    for prefix in [
        "https://okutoon.net/",
        "https://www.okutoon.net/",
        "https://okutoon.com/",
    ] {
        if let Some(raw) = q.strip_prefix(prefix) {
            let path = raw.split(['/', '?', '#']).next().ok_or(DENIED)?;
            validate(path)?;
            return Ok(one_book(details(path)?));
        }
    }
    let mut url = format!("{SITE}/api/v1/series?page={n}");
    match mode {
        "popular" => url.push_str("&sort=popular&period=daily"),
        "latest" => url.push_str("&sort=updated"),
        _ => {
            if !q.trim().is_empty() {
                url.push_str(&format!("&q={}", encode(q.trim())));
            }
            url.push_str(&format!(
                "&sort={}&period={}",
                SORT.selected(filters)?.unwrap_or("popular"),
                PERIOD.selected(filters)?.unwrap_or("daily")
            ));
            for opt in [STATUS, TYPE, ONE_SHOT, DOUJINSHI, HIDE_AI] {
                if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                    url.push_str(&format!("&{}={value}", opt.id));
                }
            }
            for name in ["min_chapters", "max_chapters"] {
                if let Ok(count) = filter_text(filters, name).parse::<u32>() {
                    url.push_str(&format!("&{name}={count}"));
                }
            }
            for genre in filter_text(filters, "categories")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                url.push_str(&format!("&categories%5B%5D={}", encode(genre)));
            }
        }
    }
    let v = json(&url)?;
    let mut books = vec![];
    for row in array(&v["data"])? {
        let slug = required(&row["slug"])?;
        validate(slug)?;
        books.push(book(
            slug,
            required(&row["title"])?,
            row["cover_url"].as_str(),
        )?);
    }
    let meta = &v["meta"];
    Ok(BookPage {
        books,
        has_next_page: meta["page"].as_u64() < meta["total_pages"].as_u64(),
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let mut v = json(&format!("{SITE}/api/v1/series/{path}"))?;
    if v["data"]["slug"] != path {
        return Err(DENIED.into());
    }
    Ok(v["data"].take())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let mut genres = row["type"]
        .as_str()
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for (key, field) in [("format_tags", "label"), ("categories", "name")] {
        genres.extend(
            row[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|tag| tag[field].as_str().map(str::to_owned)),
        );
    }
    let mut text = vec![];
    if row["is_ai_translated"] == true {
        text.push("Yapay zeka çevirisi".to_string());
    }
    if let Ok(html) = required(&row["description_html"]) {
        text.push(Node::parse(html)?.text());
    }
    if let Ok(name) = required(&row["source_credit"]["name"]) {
        text.push(name.to_string());
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        status: row["status"].as_str().map(str::to_owned),
        cover_url: cover(row["cover_url"].as_str()),
        author: row["author"]
            .as_str()
            .filter(|s| *s != "Bilinmiyor")
            .map(str::to_owned),
        description: (!text.is_empty()).then(|| text.join("\n\n")),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let v = series(path)?;
    let mut chapters = vec![];
    for row in array(&v["chapters"])? {
        let slug = required(&row["slug"])?;
        work_path(slug, "")?;
        let mut name = required(&row["title"])?.to_string();
        if v["is_ai_translated"] == true || row["is_ai_translated"] == true {
            name.push_str(" AI");
        }
        let item = chapter(
            path,
            slug,
            &name,
            row["sort_number"].as_f64().map(|n| n as f32),
        )?;
        publication.credit(&item, v["source_credit"]["name"].as_str());
        chapters.push(item);
    }
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let v = json(&format!("{SITE}/api/v1/series/{path}/chapters/{id}"))?;
    Ok(Images::Direct(
        array(&v["data"]["pages"])?
            .iter()
            .map(|page| image(SITE, required(&page["image_url"])?))
            .collect::<ResultOf<_>>()?,
    ))
}
