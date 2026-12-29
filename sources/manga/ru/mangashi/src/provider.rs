use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("По популярности", "popular"),
        ("По дате добавления", "added"),
        ("По обновлению глав", "updated"),
        ("По рейтингу", "rating"),
        ("По количеству глав", "chapters"),
        ("По году выпуска", "year"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Статус",
    options: &[
        ("Все", ""),
        ("Онгоинг", "ONGOING"),
        ("Завершён", "COMPLETED"),
        ("Хиатус", "HIATUS"),
    ],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Тип",
    options: &[
        ("Все", ""),
        ("Манга", "MANGA"),
        ("Манхва", "MANHWA"),
        ("Маньхуа", "MANHUA"),
        ("Западный комикс", "WESTERN"),
    ],
};
const AGE_RATING: Select<'static> = Select {
    id: "age_rating",
    label: "Возрастной рейтинг",
    options: &[("Все", ""), ("Без 18+", "sfw"), ("Только 18+", "adult")],
};
const YEAR: Select<'static> = Select {
    id: "year",
    label: "Год выпуска",
    options: &[
        ("Все годы", ""),
        ("2026", "2026"),
        ("2025", "2025"),
        ("2024", "2024"),
        ("2023", "2023"),
        ("2022", "2022"),
        ("2021", "2021"),
        ("2020", "2020"),
        ("2019", "2019"),
        ("2018", "2018"),
        ("2017", "2017"),
        ("2016", "2016"),
        ("2015", "2015"),
        ("2014", "2014"),
        ("2013", "2013"),
        ("2012", "2012"),
        ("2011", "2011"),
        ("2010", "2010"),
        ("2005", "2005"),
        ("2002", "2002"),
        ("1998", "1998"),
        ("1997", "1997"),
        ("1989", "1989"),
        ("1977", "1977"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        STATUS.definition(),
        KIND.definition(),
        AGE_RATING.definition(),
        YEAR.definition(),
        FilterDef::Text {
            id: "tag".into(),
            label: "Жанры +".into(),
        },
        FilterDef::Text {
            id: "exclude_tag".into(),
            label: "Жанры −".into(),
        },
    ]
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
    let sort = if mode == "latest" {
        "updated"
    } else {
        SORT.selected(filters)?.unwrap_or("popular")
    };
    let mut url = format!("{SITE}/catalog/?sort={sort}");
    for (key, opt) in [
        ("status", STATUS),
        ("type", KIND),
        ("age_rating", AGE_RATING),
        ("year", YEAR),
    ] {
        url.push_str(&format!(
            "&{key}={}",
            encode(opt.selected(filters)?.unwrap_or(""))
        ));
    }
    let tags = [
        ("tag", filter_text(filters, "tag")),
        ("exclude_tag", filter_text(filters, "exclude_tag")),
    ];
    if tags.iter().any(|(_, v)| !v.is_empty()) {
        let form = document(&format!("{SITE}/catalog/"))?;
        let options = form.select(".genre-flyout .group")?;
        for (key, terms) in tags {
            for term in terms.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let mut selected = None;
                for option in &options {
                    let id = attr(option, "input", "value")?;
                    if id.as_deref() == Some(term)
                        || field(option, "span")?.as_deref() == Some(term)
                    {
                        selected = id;
                        break;
                    }
                }
                url.push_str(&format!("&{key}={}", encode(&selected.ok_or(UNSUPPORTED)?)));
            }
        }
    }
    url.push_str(&format!(
        "&chapters_min=&chapters_max=&q={}&page={n}",
        encode(q)
    ));
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for a in doc.select("#manga-grid > a[href*='/manga/']")? {
        let path = href(&a)?;
        validate(&path)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let src = attr(&a, "img", "data-src")?.or(attr(&a, "img", "src")?);
        let title = field(&a, "h3, h4, .title")?.unwrap_or_else(|| a.text());
        books.push(book(&path, &title, src.as_deref())?);
    }
    Ok(BookPage {
        has_next_page: books.len() >= 20,
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut status = None;
    let mut genres = vec![];
    for badge in doc.select("span.tracking-widest")? {
        let txt = badge.text().to_lowercase();
        if [
            "онгоинг",
            "выпускается",
            "заверш",
            "заморож",
            "приостановл",
            "заброш",
            "хиатус",
        ]
        .iter()
        .any(|s| txt.contains(s))
        {
            status = Some(badge.text());
        }
        if ["манга", "манхва", "маньхуа", "комикс"]
            .iter()
            .any(|s| txt.contains(s))
        {
            genres.push(badge.text());
        }
    }
    for a in doc.select("a[href*='manga-genre'], a[href*='?tag=']")? {
        if !genres.contains(&a.text()) {
            genres.push(a.text());
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        genres,
        status,
        author: field(&doc, "a[href*='?author=']")?,
        cover_url: cover(attr(&doc, "meta[property='og:image']", "content")?.as_deref()),
        description: field(&doc, "div.leading-relaxed[x-ref*='descDesktop']")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut doc = document(&format!("{SITE}/{path}"))?;
    let first = attr(&doc, "#chapters-load-more a", "hx-get")?;
    let next = first.as_deref().and_then(|s| s.split_once('?'));
    let mut query = next.map(|(base, query)| (base.to_owned(), query.to_owned()));
    for _ in 1..n {
        let Some((base, params)) = query.take() else {
            return Ok(ChapterPage {
                chapters: vec![],
                has_next_page: false,
            });
        };
        let route = local_path(&base)?;
        if params.contains(['#', '\\', '\r', '\n']) || params.len() > 1024 {
            return Err(DENIED.into());
        }
        doc = document(&format!("{SITE}/{route}?{params}"))?;
        for a in doc.select("nav.flex a:last-child")? {
            if a.text().contains("Дальше")
                && let Some(href) = a.attr("href")
                && let Some((_, tail)) = href.split_once('?')
            {
                query = Some((base, tail.to_owned()));
                break;
            }
        }
    }
    let links = if n == 1 {
        "#chapters-list > a[href*='/glava']"
    } else {
        "a[href*='/glava']"
    };
    let mut chapters = vec![];
    for link in doc.select(links)? {
        let id = href(&link)?;
        let Some((_, raw)) = id
            .split_once("/glava-")
            .or_else(|| id.split_once("/glava_"))
        else {
            continue;
        };
        let number = raw
            .split(|c: char| !c.is_ascii_digit() && c != ',')
            .next()
            .and_then(|v| v.replace(',', ".").parse().ok());
        let label = link
            .select("span.chapter-title > span")?
            .iter()
            .map(|v| v.text())
            .collect::<Vec<_>>()
            .join(" ");
        if label.is_empty() {
            continue;
        }
        chapters.push(chapter(path, &id, &label, number)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: query.is_some(),
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "img.reader-image", &["data-src", "src"], false)
}
