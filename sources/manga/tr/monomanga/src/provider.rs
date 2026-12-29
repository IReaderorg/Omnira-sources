use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Tür",
    options: &[
        ("Tüm Türler", "all"),
        ("Aksiyon", "68845665ba4508edd90b6803"),
        ("Bilim Kurgu", "68853016cca6c27536e02435"),
        ("Büyü", "68845d2fba4508edd90b6a68"),
        ("Doğaüstü", "6884586a3f93b2c335a7eb23"),
        ("Dram", "6882b538a5832fa7b6621b33"),
        ("Ecchi", "46a064824d4b459e9f424b9dcacd4e61"),
        ("Fantazi", "6884575fa10f8fc8413aa59c"),
        ("Gerilim", "6884edc3188dc5d95677291a"),
        ("Gizem", "6884505d3f93b2c335a7ea7e"),
        ("Harem", "68845af9ba4508edd90b69c3"),
        ("Isekai", "68845d33e6987d135d824dbf"),
        ("Josei", "ead89dbbc1f54afd8f24deb6ef5ce0d1"),
        ("Komedi", "6883b2c8cb54dd70c707be1f"),
        ("Korku", "68845e89e6987d135d824e62"),
        ("Macera", "68845758a10f8fc8413aa599"),
        ("Okul Hayatı", "6883b2d4cb54dd70c707be25"),
        ("One-Shot", "68845446ba4508edd90b67b2"),
        ("Psikoloji", "6882b533a5832fa7b6621b30"),
        ("Romantizm", "68844e5e3f93b2c335a7ea40"),
        ("Seinen", "6882b53da5832fa7b6621b36"),
        ("Shoujo", "68844f38ba4508edd90b675e"),
        ("Shounen", "688451d63f93b2c335a7eaa6"),
        ("Spor", "6883b2cecb54dd70c707be22"),
        ("Tarihi", "6884566bba4508edd90b6806"),
        ("Trajedi", "68845e84e6987d135d824e5f"),
        ("Yaşamdan Kesitler", "6883b2dacb54dd70c707be28"),
        ("Çıplaklık", "68844e4aba4508edd90b6750"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Tüm Durumlar", "all"),
        ("Devam Ediyor", "ongoing"),
        ("Tamamlandı", "completed"),
        ("Bırakıldı", "dropped"),
        ("Ara Verildi", "hiatus"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tip",
    options: &[
        ("Tüm Tipler", "all"),
        ("Manga", "manga"),
        ("Webtoon", "webtoon"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("En Yeni", "newest"),
        ("En Eski", "oldest"),
        ("A-Z", "name_asc"),
        ("Z-A", "name_desc"),
        ("En Çok Bölüm", "most_chapters"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        GENRE.definition(),
        STATUS.definition(),
        TYPE.definition(),
        SORT.definition(),
    ]
}

use crate::next::flight;

const CDN: &str = "https://cdn.monomanga.com.tr";

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/manga?page={n}");
    match mode {
        "popular" => url.push_str("&sort=most_chapters"),
        "latest" => url.push_str("&sort=newest"),
        _ => {
            if !q.is_empty() {
                url.push_str(&format!("&search={}", encode(q)));
            }
            for opt in [GENRE, STATUS, TYPE] {
                if let Some(value) = opt.selected(filters)?.filter(|s| *s != "all") {
                    url.push_str(&format!("&{}={}", opt.id, encode(value)));
                }
            }
            url.push_str(&format!(
                "&sort={}",
                SORT.selected(filters)?.unwrap_or("newest")
            ));
        }
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("article.manga-card")? {
        if card
            .select("span")?
            .iter()
            .any(|v| v.text().eq_ignore_ascii_case("novel"))
        {
            continue;
        }
        let link = card.select_first("a")?.ok_or(BAD)?;
        let path = href(&link)?;
        validate(&path)?;
        let title = field(&card, "h3")?
            .or_else(|| link.attr("title"))
            .ok_or(BAD)?;
        books.push(book(&path, &title, attr(&card, "img", "src")?.as_deref())?);
    }
    let has_next_page = doc
        .select_first("nav[aria-label='Sayfalama'] a[aria-label='Sonraki sayfa']:not([disabled])")?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let data = flight(&component_data(&format!("{SITE}/{path}"))?, |v| {
        v["manga"].is_object() && v["initialChapters"].is_array()
    })?;
    let item = &data["manga"];
    if item["slug"] != path.strip_prefix("manga/").ok_or(BAD)?
        || item["type"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("novel"))
    {
        return Err(DENIED.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = series(path)?;
    let row = &data["manga"];
    let people = ["author", "artist"]
        .into_iter()
        .filter_map(|k| row[k].as_str())
        .collect::<Vec<_>>();
    let src = row["coverImage"]
        .as_str()
        .map(|s| image(CDN, s))
        .transpose()?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        cover_url: cover(src.as_deref()),
        author: (!people.is_empty()).then(|| people.join(", ")),
        description: row["summary"].as_str().map(str::to_owned),
        status: row["status"].as_str().map(str::to_owned),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tag| tag["name"].as_str())
            .chain(row["type"].as_str())
            .map(str::to_owned)
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = series(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut append = |rows: &Value| -> ResultOf<()> {
        for row in array(rows)? {
            let id = required(&row["slug"])?;
            work_path(id, "")?;
            if !seen.insert(id.to_owned()) {
                continue;
            }
            let num = row["chapterNumber"].as_f64();
            let title = row["title"].as_str().unwrap_or_default();
            let name = match num {
                Some(n) if title.is_empty() => format!("Bölüm {n}"),
                Some(n) if !title.to_lowercase().starts_with("bölüm") => {
                    format!("Bölüm {n}: {title}")
                }
                _ => title.to_string(),
            };
            dates.push(row["uploadDate"].as_str().unwrap_or_default().to_owned());
            chapters.push(chapter(path, id, &name, num.map(|n| n as f32))?);
            if chapters.len() > 4096 {
                return Err(LIMIT.into());
            }
        }
        Ok(())
    };
    append(&data["initialChapters"])?;
    if data["initialHasMore"] == true {
        let id = required(&data["manga"]["_id"])?;
        work_path(id, "")?;
        let base = format!("{SITE}/api/manga/{id}/chapters?sort=desc");
        if let Some(volumes) = data["manga"]["volumes"]
            .as_array()
            .filter(|v| !v.is_empty())
        {
            if volumes.len() > 8 {
                return Err(LIMIT.into());
            }
            for vol in volumes.iter().rev() {
                let min = vol["startChapter"].as_f64().ok_or(BAD)?;
                let max = vol["endChapter"].as_f64().ok_or(BAD)?;
                let page = json(&format!("{base}&minChapter={min}&maxChapter={max}"))?;
                append(&page["data"])?;
            }
        } else {
            let mut offset = array(&data["initialChapters"])?.len() as u64;
            for step in 0..8 {
                let page = json(&format!("{base}&limit=100&offset={offset}"))?;
                append(&page["data"])?;
                if page["hasMore"] != true {
                    break;
                }
                let count = array(&page["data"])?.len() as u64;
                let next = page["nextOffset"]
                    .as_u64()
                    .unwrap_or_else(|| offset.saturating_add(count));
                if next <= offset || step == 7 {
                    return Err(LIMIT.into());
                }
                offset = next;
            }
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = flight(&component_data(&format!("{SITE}/{path}/{id}"))?, |v| {
        v["chapter"]["content"].is_array()
    })?;
    Ok(Images::Direct(
        array(&data["chapter"]["content"])?
            .iter()
            .map(|src| image(CDN, required(src)?))
            .collect::<ResultOf<_>>()?,
    ))
}
