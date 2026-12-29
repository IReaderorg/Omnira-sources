use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sırala",
    options: &[
        ("En popüler", "populer"),
        ("En çok görüntülenen", "goruntulenme"),
        ("En yüksek puanlı", "puan"),
        ("En yeni eklenen", "yeni"),
        ("Son güncellenen", "guncel"),
        ("En çok takip edilen", "takip"),
        ("Alfabetik (A-Z)", "a-z"),
        ("Alfabetik (Z-A)", "z-a"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![SORT.definition()]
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
    let url = if !q.is_empty() {
        format!("{SITE}/arama?q={}&page={n}", encode(q.trim()))
    } else {
        let sort = if mode == "latest" {
            "guncel"
        } else {
            SORT.selected(filters)?.unwrap_or("populer")
        };
        format!("{SITE}/manga?sirala={sort}&page={n}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("main a[href^='/manga/']:has(h3)")? {
        let path = href(&card)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&card, "h3")?.ok_or(BAD)?,
            attr(&card, "img", "src")?.as_deref(),
        )?);
    }
    let next = format!("page={}", n.saturating_add(1));
    let has_next_page = doc.select("a[href*='page=']")?.iter().any(|a| {
        a.attr("href")
            .is_some_and(|url| url.split(['?', '&']).any(|s| s == next))
    });
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut series = None;
    for el in doc.select("script[type='application/ld+json']")? {
        let html = el.outer_html();
        let json = html
            .split_once('>')
            .ok_or(BAD)?
            .1
            .rsplit_once("</script>")
            .ok_or(BAD)?
            .0;
        if json.contains("\"ComicSeries\"") {
            series = Some(serde_json::from_str::<Value>(json).map_err(|_| BAD)?);
            break;
        }
    }
    let v = series.ok_or(BAD)?;
    let mut people = vec![];
    for row in doc.select("main dl > div")? {
        if matches!(field(&row, "dt")?.as_deref(), Some("Yazar" | "Çizer"))
            && let Some(person) = field(&row, "dd")?.filter(|s| s != "—")
        {
            people.push(person);
        }
    }
    let mut status = None;
    for row in doc.select("main *:has(> * + h1), main:has(> * + h1)")? {
        let children = row.select(":scope > *")?;
        for pair in children.windows(2) {
            if pair[1].outer_html().starts_with("<h1") {
                status = Some(pair[0].text());
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "main h1")?.ok_or(BAD)?,
        status,
        author: (!people.is_empty()).then(|| people.join(", ")),
        genres: array(&v["genre"])?
            .iter()
            .filter_map(|g| g.as_str().map(str::to_owned))
            .collect(),
        description: v["description"].as_str().map(str::to_owned),
        cover_url: cover(v["image"].as_str()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let row = crate::next::props(&doc, |v| {
        v["mangaSlug"].is_string() && v["chapters"].is_array()
    })?;
    if row["mangaSlug"] != path.strip_prefix("manga/").ok_or(DENIED)? {
        return Err(DENIED.into());
    }
    let mut chapters = vec![];
    for item in array(&row["chapters"])?.iter().rev() {
        let id = required(&item["slug"])?;
        work_path(id, "")?;
        let number = item["number"].as_f64().ok_or(BAD)?;
        let mut name = format!("Bölüm {number}");
        if let Some(title) = item["title"].as_str().filter(|s| !s.is_empty()) {
            name.push_str(&format!(": {title}"));
        }
        chapters.push(chapter(path, id, &name, Some(number as f32))?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}/{id}"))?;
    let row = crate::next::props(&doc, |v| v["slug"].is_string() && v["images"].is_array())?;
    if row["slug"] != id {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for page in array(&row["images"])? {
        urls.push((
            page["position"].as_u64().ok_or(BAD)?,
            image(SITE, required(&page["url"])?)?,
        ));
    }
    urls.sort_by_key(|item| item.0);
    Ok(Images::Direct(
        urls.into_iter().map(|item| item.1).collect(),
    ))
}
