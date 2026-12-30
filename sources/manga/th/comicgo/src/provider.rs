use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "เรียงตาม",
    options: &[
        ("เกี่ยวข้อง", "relevance"),
        ("อัปเดตล่าสุด", "latest"),
        ("ยอดนิยม", "popular"),
        ("คะแนน", "rating"),
        ("บุ๊กมาร์ก", "bookmarks"),
        ("จำนวนตอน", "chapters"),
        ("ทั้งหมด", ""),
        ("กำลังอัปเดต", "ongoing"),
        ("จบแล้ว", "completed"),
        ("พักการอัปเดต", "hiatus"),
        ("ยกเลิก", "cancelled"),
        ("เร็วๆ นี้", "upcoming"),
        ("ทั้งหมด", ""),
        ("10+", "10"),
        ("50+", "50"),
        ("100+", "100"),
        ("ทั้งหมด", ""),
        ("7+", "7"),
        ("8+", "8"),
        ("9+", "9"),
        ("มีครบทุกแนว", "all"),
        ("อย่างน้อย 1 แนว", "any"),
        ("manga", "มังงะ"),
        ("manhwa", "มังฮวา"),
        ("manhua", "มังฮัว"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "สถานะ",
    options: &[
        ("ทั้งหมด", ""),
        ("กำลังอัปเดต", "ongoing"),
        ("จบแล้ว", "completed"),
        ("พักการอัปเดต", "hiatus"),
        ("ยกเลิก", "cancelled"),
        ("เร็วๆ นี้", "upcoming"),
        ("ทั้งหมด", ""),
        ("10+", "10"),
        ("50+", "50"),
        ("100+", "100"),
        ("ทั้งหมด", ""),
        ("7+", "7"),
        ("8+", "8"),
        ("9+", "9"),
        ("มีครบทุกแนว", "all"),
        ("อย่างน้อย 1 แนว", "any"),
        ("manga", "มังงะ"),
        ("manhwa", "มังฮวา"),
        ("manhua", "มังฮัว"),
    ],
};
const MINCHAPTERS: Select<'static> = Select {
    id: "minChapters",
    label: "จำนวนตอนขั้นต่ำ",
    options: &[
        ("ทั้งหมด", ""),
        ("10+", "10"),
        ("50+", "50"),
        ("100+", "100"),
        ("ทั้งหมด", ""),
        ("7+", "7"),
        ("8+", "8"),
        ("9+", "9"),
        ("มีครบทุกแนว", "all"),
        ("อย่างน้อย 1 แนว", "any"),
        ("manga", "มังงะ"),
        ("manhwa", "มังฮวา"),
        ("manhua", "มังฮัว"),
    ],
};
const MINRATING: Select<'static> = Select {
    id: "minRating",
    label: "คะแนนขั้นต่ำ",
    options: &[
        ("ทั้งหมด", ""),
        ("7+", "7"),
        ("8+", "8"),
        ("9+", "9"),
        ("มีครบทุกแนว", "all"),
        ("อย่างน้อย 1 แนว", "any"),
        ("manga", "มังงะ"),
        ("manhwa", "มังฮวา"),
        ("manhua", "มังฮัว"),
    ],
};
const TAXAMATCH: Select<'static> = Select {
    id: "taxaMatch",
    label: "การจับคู่แนวที่เลือก",
    options: &[
        ("มีครบทุกแนว", "all"),
        ("อย่างน้อย 1 แนว", "any"),
        ("manga", "มังงะ"),
        ("manhwa", "มังฮวา"),
        ("manhua", "มังฮัว"),
    ],
};
const SELFTRANSLATED: Select<'static> = Select {
    id: "selfTranslated",
    label: "เฉพาะแปลเอง",
    options: &[("ทั้งหมด", ""), ("ใช่", "1")],
};
const ADULTONLY: Select<'static> = Select {
    id: "adultOnly",
    label: "เฉพาะเนื้อหาผู้ใหญ่ 18+",
    options: &[("ทั้งหมด", ""), ("ใช่", "1")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        MINCHAPTERS.definition(),
        MINRATING.definition(),
        TAXAMATCH.definition(),
        SELFTRANSLATED.definition(),
        ADULTONLY.definition(),
        FilterDef::Text {
            id: "types".into(),
            label: "ประเภท".into(),
        },
        FilterDef::Text {
            id: "taxa".into(),
            label: "แนว".into(),
        },
        FilterDef::Text {
            id: "excludeTaxa".into(),
            label: "ยกเว้นแนว".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "comic/")
}

fn search_filters(url: &mut String, filters: &[FilterValue]) -> ResultOf<()> {
    for def in [
        SORT,
        STATUS,
        MINCHAPTERS,
        MINRATING,
        SELFTRANSLATED,
        ADULTONLY,
        TAXAMATCH,
    ] {
        let default = match def.id {
            "sort" => "relevance",
            "taxaMatch" => "all",
            _ => "",
        };
        let value = def.selected(filters)?.unwrap_or(default);
        if !value.is_empty() {
            url.push_str(&format!("&{}={value}", def.id));
        }
    }
    let types = filter_text(filters, "types");
    if !types.is_empty() {
        let mut excluded = vec!["manga", "manhwa", "manhua"];
        for name in types.split(',').map(str::trim) {
            let value = match name {
                "มังงะ" | "manga" => "manga",
                "มังฮวา" | "manhwa" => "manhwa",
                "มังฮัว" | "manhua" => "manhua",
                _ => return Err(UNSUPPORTED.into()),
            };
            excluded.retain(|s| *s != value);
        }
        url.push_str(&format!("&excludeTypes={}", encode(&excluded.join(","))));
    }
    let keys = ["taxa", "excludeTaxa"];
    if keys.iter().all(|key| filter_text(filters, key).is_empty()) {
        url.push_str("&taxa=&excludeTaxa=");
        return Ok(());
    }
    let data = xhr_json(&format!("{SITE}/api/v1/taxa"))?;
    let options = array(&data["items"])?;
    for key in keys {
        let mut values = vec![];
        for term in filter_text(filters, key)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let opt = options
                .iter()
                .find(|v| v["slug"] == term || v["name"] == term)
                .ok_or(UNSUPPORTED)?;
            values.push(required(&opt["slug"])?);
        }
        url.push_str(&format!("&{key}={}", encode(&values.join(","))));
    }
    Ok(())
}

fn item(row: &Value) -> ResultOf<BookItem> {
    let path = format!("comic/{}", required(&row["slug"])?);
    validate(&path)?;
    let mut result = book(&path, required(&row["title"])?, row["cover"]["lg"].as_str())?;
    result.author = row["author"].as_str().map(str::to_string);
    Ok(result)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let path = local_path(q)?;
        let (kind, rest) = path.split_once('/').ok_or(DENIED)?;
        let slug = rest.split('/').next().ok_or(DENIED)?;
        work_path(slug, "")?;
        let path = match kind {
            "comic" => format!("comic/{slug}"),
            "read" => {
                let data = xhr_json(&format!("{SITE}/api/v1/chapters/{slug}"))?;
                format!("comic/{}", required(&data["comic"]["slug"])?)
            }
            _ => return Err(DENIED.into()),
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/api/v1/search?page={n}&limit=60");
    if matches!(mode, "popular" | "latest") {
        url.push_str(&format!("&sort={mode}"));
    } else {
        url.push_str(&format!("&q={}", encode(q)));
        search_filters(&mut url, filters)?;
    }
    let data = xhr_json(&url)?;
    let mut books = vec![];
    for hit in array(&data["hits"])? {
        books.push(item(&hit["comic"])?);
    }
    Ok(BookPage {
        books,
        has_next_page: u64::from(n) < data["totalPages"].as_u64().ok_or(BAD)?,
    })
}

fn comic(slug: &str) -> ResultOf<Value> {
    let data = xhr_json(&format!("{SITE}/api/v1/comics/{slug}"))?;
    if data["comic"]["slug"] != slug {
        return Err(DENIED.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = comic(path.strip_prefix("comic/").ok_or(DENIED)?)?;
    let row = &data["comic"];
    let card = item(row)?;
    let mut genres = vec![];
    genres.extend(row["type"].as_str().map(str::to_string));
    let taxa = if row["taxa"].is_null() {
        &row["genres"]
    } else {
        &row["taxa"]
    };
    for taxon in array(taxa)? {
        genres.push(required(&taxon["name"])?.into());
    }
    Ok(BookDetails {
        key: card.key,
        title: card.title,
        author: card.author,
        cover_url: card.cover_url,
        genres,
        description: row["description"].as_str().map(str::to_string),
        status: row["status"].as_str().map(str::to_string),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let mut dates = vec![];
    let slug = path.strip_prefix("comic/").ok_or(DENIED)?;
    let list = if n == 1 {
        comic(slug)?["chapters"].take()
    } else {
        xhr_json(&format!(
            "{SITE}/api/v1/comics/{slug}/chapters?order=desc&page={n}"
        ))?
    };
    let more = u64::from(n) < list["totalPages"].as_u64().ok_or(BAD)?;
    let mut chapters = vec![];
    for row in array(&list["items"])? {
        if row["access"]["gated"].as_bool().ok_or(DENIED)? {
            continue;
        }
        let id = required(&row["slug"])?;
        work_path(id, "")?;
        let number = row["number"].as_f64().ok_or(BAD)?;
        let raw = row["title"].as_str().unwrap_or("");
        let title = if raw.starts_with("ตอนที่ ") {
            raw.to_string()
        } else {
            format!("ตอนที่ {number} {raw}")
        };
        let item = chapter(path, id, &title, Some(number as f32))?;
        if row["isSelfTranslated"] == true {
            publication.credit(&item, Some("แปลเอง"));
        }
        dates.push(row["publishedAt"].as_str().unwrap_or_default().to_owned());
        chapters.push(item);
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        publication,
        page: ChapterPage {
            chapters,
            has_next_page: more,
        },
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!("{SITE}/api/v1/chapters/{id}/pages"))?;
    let mut urls = vec![];
    let mut transient = false;
    for row in array(&data["pages"])? {
        let url = image(SITE, required(&row["src"])?)?;
        transient |= url.contains('?');
        urls.push(url);
    }
    if transient {
        Ok(Images::Temporary(urls))
    } else {
        Ok(Images::Direct(urls))
    }
}
