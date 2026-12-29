use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "แนว",
    options: &[
        ("ทั้งหมด", "all"),
        ("อ่านมังงะ", "Manga"),
        ("มังงะเกาหลี", "Manhwa"),
        ("มังงะจีน", "Manhua"),
        ("ต่อสู้", "Action"),
        ("ผจญภัย", "Adventure"),
        ("ดราม่า", "Drama"),
        ("แฟนตาซี", "Fantasy"),
        ("จิตวิทยา", "Psychological"),
        ("โชเน็น", "Shounen"),
        ("เหนือธรรมชาติ", "Supernatural"),
        ("ราชันยมทูต", "King-of-hell"),
        ("ต่างโลก", "Isekai"),
        ("ผู้ใหญ่", "Adult"),
        ("ดาร์กแฟนตาซี", "Dark-fantasy"),
        ("ระบบ", "System"),
        ("จอมยุทธ์", "Murim"),
        ("ชีวิตประจำวัน", "life-style"),
        ("ตลก", "Funny"),
        ("โรแมนซ์", "Romance"),
        ("โชโจ", "Shoujo"),
        ("โดจิน", "Dojin"),
        ("ฮาเร็ม", "Harem"),
        ("ย้อนยุค", "Retro"),
        ("สยองขวัญ", "Horror"),
        ("โจเซย์", "Josei"),
        ("เวทมนตร์", "Magician"),
        ("ลึกลับ", "Mysterious"),
        ("เกิดใหม่", "Reborn"),
        ("ล้างแค้น", "Avenge"),
        ("ไซ-ไฟ", "Sci-fi"),
        ("โศกนาฏกรรม", "Tragedy"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if local_path(path)? != path {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let raw = local_path(q)?;
        let path = raw
            .rsplit_once("-ep")
            .filter(|(_, n)| decimal(n).is_ok())
            .map_or(raw.as_str(), |(slug, _)| slug);
        validate(path)?;
        return Ok(one_book(details(path)?));
    }
    let popular = mode == "popular";
    let route = if popular {
        String::new()
    } else if !q.is_empty() {
        format!("search?keyword={}&page={n}", encode(q))
    } else {
        let slug = if mode == "latest" {
            "all"
        } else {
            GENRE.selected(filters)?.unwrap_or("all")
        };
        format!("genres/{slug}/{n}")
    };
    let doc = document(&format!("{SITE}/{route}"))?;
    let mut books = vec![];
    for row in doc.select(if popular {
        "#rail-pop .card"
    } else {
        "article.card"
    })? {
        let Some(a) = row.select_first("h3.card__title a")? else {
            continue;
        };
        let src =
            attr(&row, ".card__cover img", "data-src")?.or(attr(&row, ".card__cover img", "src")?);
        books.push(book(&href(&a)?, &a.text(), src.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: !popular
            && doc
                .select_first("nav.pager .pager__cur + a[href]")?
                .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let data = linked_data(&doc)?;
    let mut genres = vec![];
    genres.extend(field(&doc, "a.d-type")?);
    for row in doc.select("dl.facts div")? {
        if field(&row, "dt")?.is_some_and(|s| s.contains("แนว")) {
            genres.extend(field(&row, "dd")?);
            break;
        }
    }
    let cover_url = cover(
        attr(&doc, ".d-cover img", "src")?
            .as_deref()
            .or(data["image"].as_str()),
    );
    Ok(BookDetails {
        key,
        title: required(&data["name"])?.into(),
        genres,
        description: data["description"].as_str().map(str::to_string),
        cover_url,
        status: None,
        author: None,
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut links = doc.select("#ch-list a.ch")?;
    links.extend(doc.select("details.ch-rest a[href]")?.into_iter().rev());
    let mut chapters = vec![];
    for a in links {
        let title = field(&a, ".ch__no")?.unwrap_or_else(|| a.text());
        let number = title
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .find_map(|s| s.parse().ok());
        chapters.push(chapter(path, &href(&a)?, &title, number)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let data = crate::next::props(&doc, |v| {
        v["images"].is_array() && v.get("latestHref").is_some()
    })?;
    let mut urls = vec![];
    for item in array(&data["images"])? {
        let src = required(item)?;
        if !src.starts_with('/') || src.starts_with("//") {
            return Err(DENIED.into());
        }
        urls.push(image(SITE, src)?);
    }
    Ok(Images::Direct(urls))
}
