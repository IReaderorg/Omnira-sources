use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select { id: "sort", label: "Sıralama", options: &[
    ("En Popüler", "popular"),
    ("Son Güncelleme", "updated"),
    ("Yeni Eklenen", "newest"),
    ("En Yüksek Puan", "rated"),
    ("En Çok Görüntülenen", "views"),
] };
const STATUS: Select<'static> = Select { id: "status", label: "Durum", options: &[
    ("Tümü", ""),
    ("Devam Ediyor", "ongoing"),
    ("Tamamlandı", "completed"),
    ("Ara Verildi", "hiatus"),
] };
const TYPE: Select<'static> = Select { id: "type", label: "Tür", options: &[
    ("Tümü", ""),
    ("Manga", "Manga"),
    ("Manhwa", "Manhwa"),
    ("Manhua", "Manhua"),
    ("Webtoon", "Webtoon"),
] };
const GENRE: Select<'static> = Select { id: "genre", label: "Kategori", options: &[
    ("Tümü", ""),
    ("Aksiyon", "Action"),
    ("Macera", "Adventure"),
    ("Komedi", "Comedy"),
    ("Şeytan", "Demon"),
    ("Drama", "Drama"),
    ("Ecchi", "Ecchi"),
    ("Fantastik", "Fantasy"),
    ("Harem", "Harem"),
    ("Tarihi", "Historical"),
    ("Korku", "Horror"),
    ("Isekai", "Isekai"),
    ("Dövüş Sanatları", "Martial Arts"),
    ("Yetişkin", "Mature"),
    ("Reenkarnasyon", "Reincarnation"),
    ("Romantik", "Romance"),
    ("Okul Hayatı", "School Life"),
    ("Bilim Kurgu", "Sci-Fi"),
    ("Seinen", "Seinen"),
    ("Shounen", "Shounen"),
    ("Doğaüstü", "Supernatural"),
    ("Trajedi", "Tragedy"),
] };

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition(), STATUS.definition(), TYPE.definition(), GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let genre = GENRE.selected(filters)?.unwrap_or_default();
    let mut url = format!("{SITE}/api/mangas");
    if !genre.is_empty() { url.push_str(&format!("/genre/{}", encode(genre))); }
    let mut args = vec![];
    if !q.trim().is_empty() && genre.is_empty() { args.push(format!("q={}", encode(q.trim()))); }
    let sort = match mode {
        "popular" => "popular", "latest" => "updated", _ => SORT.selected(filters)?.unwrap_or("popular"),
    };
    args.push(format!("sort={sort}"));
    for opt in [STATUS, TYPE] {
        if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("{}={}", opt.id, encode(value)));
        }
    }
    let data = json(&format!("{url}?{}&page={n}&limit=20", args.join("&")))?;
    let mut books = vec![];
    for row in array(&data["mangas"])? {
        let path = format!("manga/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(&path, required(&row["title"])?, row["coverUrl"].as_str())?);
    }
    Ok(BookPage { books, has_next_page: data["page"].as_u64() < data["pages"].as_u64() })
}

fn series(path: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?.trim_end_matches('/');
    let data = json(&format!("{SITE}/api/mangas/slug/{slug}"))?;
    if data["slug"] != slug { return Err(DENIED.into()); }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = series(path)?;
    let people = ["author", "artist"].into_iter().filter_map(|k| row[k].as_str()).collect::<Vec<_>>();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"), title: required(&row["title"])?.into(), cover_url: cover(row["coverUrl"].as_str()),
        author: (!people.is_empty()).then(|| people.join(", ")), status: row["status"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        genres: row["type"].as_str().into_iter().chain(row["genres"].as_array().into_iter().flatten().filter_map(Value::as_str)).map(str::to_owned).collect(),
    })
}

fn open(row: &Value) -> bool {
    row.get("locked").is_none_or(|flag| flag == false)
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = series(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapters"])?.iter().filter(|v| open(v)) {
        let number = row["number"].as_f64().ok_or(BAD)?;
        dates.push(row["publishAt"].as_str().or_else(|| row["createdAt"].as_str()).unwrap_or_default().to_owned());
        chapters.push(chapter(path, required(&row["_id"])?, required(&row["title"])?, Some(number as f32))?);
    }
    upload_dates(&mut chapters, &dates);
    chapters.sort_by(|a, b| b.number.partial_cmp(&a.number).unwrap_or(std::cmp::Ordering::Equal));
    Ok(ChapterPage { chapters, has_next_page: false })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = series(path)?;
    let manga = required(&data["_id"])?;
    work_path(manga, "")?;
    let ch = array(&data["chapters"])?.iter().find(|v| v["_id"] == id && open(v)).ok_or(DENIED)?;
    let num = ch["number"].as_f64().ok_or(BAD)?;
    let v = json(&format!("{SITE}/api/mangas/{manga}/chapters/{num}/pages"))?;
    let mut pages = vec![];
    for row in array(&v["pages"])? {
        let url = image(SITE, required(&row["signedUrl"])?)?;
        if origin(&url)? != SITE { return Err(DENIED.into()); }
        pages.push((row["pageNumber"].as_u64().ok_or(BAD)?, url));
    }
    pages.sort_by_key(|(num, _)| *num);
    Ok(Images::Temporary(pages.into_iter().map(|(_, url)| url).collect()))
}
