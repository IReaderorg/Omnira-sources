use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sıralama",
    options: &[
        ("En Yeni", "new"),
        ("Son Güncellenen", "updated"),
        ("Trend", "trending"),
        ("Popüler", "popular"),
        ("Puan", "rating"),
        ("A-Z", "alpha"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tür",
    options: &[
        ("Hepsi", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
        ("Webtoon", "webtoon"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Hepsi", ""),
        ("Devam Ediyor", "ONGOING"),
        ("Tamamlandı", "COMPLETED"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Kategori",
    options: &[
        ("Hepsi", ""),
        ("Adaptasyon", "adaptasyon"),
        ("Aile", "aile"),
        ("Akademi", "akademi"),
        ("Aksiyon", "aksiyon"),
        ("Baba & Cocuk", "baba-cocuk"),
        ("Bilim Kurgu", "bilim-kurgu"),
        ("Buyu", "buyu"),
        ("Canavar", "canavar"),
        ("Cok Guclu", "cok-guclu"),
        ("Dahi", "dahi"),
        ("Deha", "deha"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Eglence", "eglence"),
        ("Fantastik", "fantastik"),
        ("Fantazi", "fantazi"),
        ("Geri Donen", "geri-donen"),
        ("Gerileme", "gerileme"),
        ("Gerilim", "gerilim"),
        ("Gizem", "gizem"),
        ("Gunluk Hayat", "gunluk-hayat"),
        ("Harem", "harem"),
        ("Hayatta Kalma", "hayatta-kalma"),
        ("Hayattan Kesitler", "hayattan-kesitler"),
        ("Hayvanlar", "hayvanlar"),
        ("Intikam", "intikam"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Karanlik", "karanlik"),
        ("Komedi", "komedi"),
        ("Korku", "korku"),
        ("Kule", "kule"),
        ("Macera", "macera"),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Meka", "meka"),
        ("Modern", "modern"),
        ("Modern Hayat", "modern-hayat"),
        ("Murim", "murim"),
        ("Muzik", "muzik"),
        ("Okul", "okul"),
        ("Okul Hayati", "okul-hayati"),
        ("Psikoloji", "psikoloji"),
        ("Psikolojik", "psikolojik"),
        ("Reenkarnasyon", "reenkarnasyon"),
        ("Romantik", "romantik"),
        ("Romantizm", "romantizm"),
        ("Sanal Gerceklik", "sanal-gerceklik"),
        ("Seinen", "seinen"),
        ("Seytan", "seytan"),
        ("Shoujo", "shoujo"),
        ("Shounen", "shounen"),
        ("Sihir", "sihir"),
        ("Sistem", "sistem"),
        ("Superkahraman", "superkahraman"),
        ("Supernatural", "supernatural"),
        ("Tarihi", "tarihi"),
        ("Trajedi", "trajedi"),
        ("Vampir", "vampir"),
        ("Video Oyunlari", "video-oyunlari"),
        ("Villain", "villain"),
        ("Yandere", "yandere"),
        ("Zindan", "zindan"),
    ],
};
const TAG: Select<'static> = Select {
    id: "tag",
    label: "Etiket",
    options: &[
        ("Hepsi", ""),
        ("Aksiyon", "aksiyon"),
        ("Asiri Guclu", "asiri-guclu"),
        ("Avci", "avci"),
        ("Buyu", "buyu"),
        ("Buyucu", "buyucu"),
        ("Buyulu", "buyulu"),
        ("Canavar", "canavar"),
        ("Dahi Mc", "dahi-mc"),
        ("Dogaustu", "dogaustu"),
        ("Dovus Sanatlari", "dovus-sanatlari"),
        ("Fantastik", "fantastik"),
        ("Fantazi", "fantazi"),
        ("Gunluk Hayat", "gunluk-hayat"),
        ("Harem", "harem"),
        ("Isekai", "isekai"),
        ("Komedi", "komedi"),
        ("Korku", "korku"),
        ("Manga", "manga"),
        ("Manga Turkce", "manga-turkce"),
        ("Manhwa", "manhwa"),
        ("Manhwa Turkce", "manhwa-turkce"),
        ("Okul Hayati", "okul-hayati"),
        ("Psikolojik", "psikolojik"),
        ("Reenkarnasyon", "reenkarnasyon"),
        ("Romantik", "romantik"),
        ("Seviye Atlama", "seviye-atlama"),
        ("Sistem", "sistem"),
        ("Supernatural", "supernatural"),
        ("Trajedi", "trajedi"),
        ("Zindan", "zindan"),
        ("Zombi", "zombi"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        TYPE.definition(),
        STATUS.definition(),
        GENRE.definition(),
        TAG.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "series/")
}

fn more(data: &Value) -> ResultOf<bool> {
    Ok(data["page"].as_u64().ok_or(BAD)? < data["totalPages"].as_u64().ok_or(BAD)?)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/series/")) {
        let path = format!("series/{}", raw.split(['/', '?']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut url = format!("{SITE}/api/series?");
    if !q.is_empty() {
        url.push_str(&format!("search={}&", encode(q)));
    }
    let sort = match mode {
        "popular" => "popular",
        "latest" => "updated",
        _ => SORT.selected(filters)?.unwrap_or("new"),
    };
    url.push_str(&format!("sort={sort}"));
    if mode == "search" {
        for (param, item) in [
            ("type", TYPE.selected(filters)?),
            ("status", STATUS.selected(filters)?),
            ("genre", GENRE.selected(filters)?),
            ("tag", TAG.selected(filters)?),
        ] {
            if let Some(value) = item.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&{param}={}", encode(value)));
            }
        }
    }
    url.push_str(&format!("&page={n}"));
    let data = xhr_json(&url)?;
    let mut books = vec![];
    for row in array(&data["items"])? {
        let path = format!("series/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["coverImageUrl"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more(&data)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = xhr_json(&format!("{SITE}/api/{path}"))?;
    if data["slug"] != path.strip_prefix("series/").ok_or(DENIED)? {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    for (group, key) in [("genres", "genre"), ("tags", "tag")] {
        if let Some(items) = data[group].as_array() {
            for item in items {
                let label = required(&item[key]["name"])?.to_owned();
                if !genres.contains(&label) {
                    genres.push(label);
                }
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&data["title"])?.into(),
        genres,
        author: None,
        status: data["status"].as_str().map(str::to_owned),
        description: data["description"]
            .as_str()
            .map(str::trim)
            .map(str::to_owned),
        cover_url: cover(data["coverImageUrl"].as_str()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let data = xhr_json(&format!("{SITE}/api/{path}/chapters?pageSize=100&page={n}"))?;
    let mut chapters = vec![];
    for item in array(&data["items"])? {
        if item["isChapterLocked"] != false {
            continue;
        }
        let id = required(&item["id"])?;
        work_path(id, "")?;
        let number = item["number"].as_f64().map(|n| n as f32);
        chapters.push(chapter(path, id, required(&item["title"])?, number)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: more(&data)?,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    work_path(id, "")?;
    let data = xhr_json(&format!("{SITE}/api/chapters/{id}"))?;
    let mut pages = vec![];
    for item in array(&data["pages"])? {
        pages.push((
            item["index"].as_u64().ok_or(BAD)?,
            image(SITE, required(&item["imageUrl"])?)?,
        ));
    }
    pages.sort_by_key(|(index, _)| *index);
    Ok(Images::Direct(
        pages.into_iter().map(|(_, url)| url).collect(),
    ))
}
