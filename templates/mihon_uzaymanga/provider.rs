//! Keiyoushi UzayManga.kt, Svelte data mapping and Filters.kt. Apache-2.0.
use crate::{CDN, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component, templates::catalog::Select};

const FILTERS: &[Select<'static>] = &[
    Select {
        id: "sort",
        label: "Sıralama",
        options: &[
            ("En Yeni", "new"),
            ("En Popüler", "popular"),
            ("A-Z", "name"),
            ("Son Güncelleme", "update"),
        ],
    },
    Select {
        id: "category",
        label: "Kategori",
        options: &[
            ("Seçiniz...", ""),
            ("Aksiyon", "aksiyon"),
            ("Avcı", "avci"),
            ("Bebek", "bebek"),
            ("Büyü", "buyu"),
            ("Canavar", "canavar"),
            ("Çete", "cete"),
            ("Cin", "cin"),
            ("Cin-serisi", "cin-serisi"),
            ("Doğaüstü", "dogaustu"),
            ("Doktor", "doktor"),
            ("Dövüş", "dovus"),
            ("Dövüş-sanatları", "dovus-sanatlari"),
            ("Dram", "dram"),
            ("Drama", "drama"),
            ("Ecchi", "ecchi"),
            ("Fantastik", "fantastik"),
            ("Fantezi", "fantezi"),
            ("Geçmişe-dönme", "gecmise-donme"),
            ("Geri-dönüş", "geri-donus"),
            ("Gizem", "gizem"),
            ("Harem", "harem"),
            ("Hayattan-kesitler", "hayattan-kesitler"),
            ("Intikam", "intikam"),
            ("Isekai", "isekai"),
            ("Komedi", "komedi"),
            ("Kule", "kule"),
            ("Macera", "macera"),
            ("Manhua", "manhua"),
            ("Manhwa", "manhwa"),
            ("Mature", "mature"),
            ("Murim", "murim"),
            ("Okul", "okul"),
            ("Okul-hayatı", "okul-hayati"),
            ("Oyun", "oyun"),
            ("Peri", "peri"),
            ("Reankarnasyon", "reankarnasyon"),
            ("Reankarne", "reankarne"),
            ("Romantik", "romantik"),
            ("Romantizm", "romantizm"),
            ("Sanal-gerçeklik", "sanal-gerceklik"),
            ("Sci-fi", "sci-fi"),
            ("Seinen", "seinen"),
            ("Şeytani", "seytani"),
            ("Shounen", "shounen"),
            ("Şiddet", "siddet"),
            ("Sistem", "sistem"),
            ("Spor", "spor"),
            ("Super-güç", "super-guc"),
            ("Tarihi", "tarihi"),
            ("Trajedi", "trajedi"),
            ("Uzay Manga", "uzay-manga"),
            ("Webtoon", "webtoon"),
            ("Yetişkin", "yetiskin"),
            ("Yıldız", "yildiz"),
            ("Zindan", "zindan"),
            ("Zindanlar", "zindanlar"),
            ("Zorbalar", "zorbalar"),
        ],
    },
    Select {
        id: "status",
        label: "Durum",
        options: &[
            ("Seçiniz...", ""),
            ("Devam Ediyor", "1"),
            ("Tamamlandı", "2"),
            ("Durduruldu", "3"),
        ],
    },
    Select {
        id: "country",
        label: "Ülke",
        options: &[
            ("Seçiniz...", ""),
            ("Japonya", "1"),
            ("Güney Kore", "2"),
            ("Çin", "3"),
            ("Diğer", "4"),
        ],
    },
];

pub fn filters() -> Vec<FilterDef> {
    FILTERS.iter().map(Select::definition).collect()
}

fn slug(value: &str) -> ResultOf<&str> {
    if value.is_empty()
        || value.len() > 200
        || !value
            .chars()
            .all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(value)
}

pub fn validate(path: &str) -> ResultOf<()> {
    slug(path.strip_prefix("manga/").ok_or(DENIED)?).map(|_| ())
}

#[path = "../mihon_regional/svelte.rs"]
mod svelte;
use svelte::Table;

impl Table {
    // SvelteData resolves the table reference before reading the primitive.
    // String slugs (including leading zeros) keep their exact spelling.
    fn identifier(&self, record: &Value) -> ResultOf<String> {
        let value = self.at(&record["slug"])?;
        if let Some(text) = value.as_str() {
            return slug(text).map(str::to_owned);
        }
        Ok(value.as_u64().ok_or(BAD)?.to_string())
    }

    fn integer(&self, position: &Value) -> Option<u64> {
        let value = self.at(position).ok()?;
        value.as_u64().or_else(|| value.as_str()?.parse().ok())
    }

    fn work(&self, path: &str) -> ResultOf<&Value> {
        let obj = self.root("series")?;
        if self.identifier(obj)? != path.trim_start_matches("manga/") {
            return Err(DENIED.into());
        }
        Ok(obj)
    }

    fn card(&self, obj: &Value) -> ResultOf<BookItem> {
        let name = self.string(obj, "name").ok_or(BAD)?;
        let key = self.identifier(obj)?;
        let url = self.string(obj, "image").and_then(|s| picture(s).ok());
        book(&format!("manga/{key}"), name, url.as_deref())
    }
}

fn picture(src: &str) -> ResultOf<String> {
    if src.starts_with("https://") {
        image(SITE, src)
    } else {
        image(CDN, src.trim_start_matches('/'))
    }
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(rest) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let mut books = vec![];
        if n == 1 {
            // Decode the first path component only. Query and fragment text
            // never become part of the SvelteKit data route.
            let raw = rest.split(['/', '?', '#']).next().ok_or(BAD)?;
            let decoded = decode_query_value(raw)?;
            let path = format!("manga/{}", slug(&decoded)?);
            let table = series(&path)?;
            books.push(table.card(table.work(&path)?)?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let route = if mode == "latest" {
        format!("__data.json?page={n}")
    } else {
        let mut url = format!("manga/__data.json?page={n}&x-sveltekit-invalidated=001");
        if !q.is_empty() {
            url.push_str(&format!("&search={}", encode_query_component(q)));
        }
        for def in FILTERS {
            let default = match (mode, def.id) {
                ("popular", "sort") => "popular",
                (_, "sort") => "new",
                _ => "",
            };
            let value = def.selected(filters)?.unwrap_or(default);
            if !value.is_empty() {
                url.push_str(&format!("&{}={value}", def.id));
            }
        }
        url
    };
    let table = Table::load(&route, false)?;
    let (list, has_next_page) = if mode == "latest" {
        let last = table.root("lastEpisodes")?;
        let page = |field: &str| table.integer(&last[field]).unwrap_or(1);
        (
            array(table.at(&last["data"])?)?,
            page("currentPage") < page("totalPage"),
        )
    } else {
        let list = array(table.root("series")?)?;
        (list, list.len() == 20)
    };
    let mut books = vec![];
    for index in list {
        books.push(table.card(table.at(index)?)?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn series(path: &str) -> ResultOf<Table> {
    Table::load(
        &format!("{path}/__data.json?x-sveltekit-invalidated=001"),
        false,
    )
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let table = series(path)?;
    let row = table.work(path)?;
    let item = table.card(row)?;
    let status = match table.integer(&row["status"]) {
        Some(1) => Some("Ongoing".into()),
        Some(2) => Some("Completed".into()),
        Some(3) => Some("On hiatus".into()),
        _ => None,
    };
    let mut genres = vec![];
    if let Ok(categories) = table.at(&row["resolvedCategories"]) {
        for pos in array(categories)? {
            if let Some(title) = table.string(table.at(pos)?, "title") {
                genres.push(title.into());
            }
        }
    }
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: None,
        description: table.string(row, "description").map(str::to_owned),
        status,
        genres,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    let mut dates = vec![];
    if n == 1 {
        let table = series(path)?;
        let row = table.work(path)?;
        for pos in array(table.at(&row["SeriesEpisode"])?)? {
            let ep = table.at(pos)?;
            // A placeholder has no route. A present but invalid reference
            // still indicates a corrupt response and must fail validation.
            if ep.is_null() || ep.as_object().is_some_and(|row| !row.contains_key("slug")) {
                continue;
            }
            let id = table.identifier(ep)?;
            let order = table
                .at(&ep["order"])
                .ok()
                .and_then(|v| match v {
                    Value::Number(num) => Some(num.to_string()),
                    Value::String(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            let order = order.strip_suffix(".0").unwrap_or(&order);
            let mut name = format!("Bölüm {order}").trim_end().to_string();
            if let Some(title) = table
                .string(ep, "name")
                .filter(|s| *s != order && !s.is_empty())
            {
                name = if order.is_empty() {
                    title.into()
                } else {
                    format!("{name} - {title}")
                };
            }
            let created = table
                .at(&ep["createdDate"])
                .ok()
                .and_then(|date| date[1].as_str());
            dates.push(created.unwrap_or_default().to_owned());
            chapters.push(chapter(path, &id, &name, order.parse().ok())?);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let table = series(&format!("{path}/{}", slug(id)?))?;
    let ep = table.root("episode")?;
    if let Ok(parent) = table.root("series")
        && parent.get("slug").is_some()
        && table.identifier(parent)? != path.strip_prefix("manga/").ok_or(DENIED)?
    {
        return Err(DENIED.into());
    }
    if ep.get("slug").is_some() && table.identifier(ep)? != id {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for index in array(table.at(&ep["images"])?)? {
        let value = table.at(index)?;
        if !value.is_null() {
            urls.push(picture(required(value)?)?);
        }
    }
    Ok(Images::Direct(urls))
}
