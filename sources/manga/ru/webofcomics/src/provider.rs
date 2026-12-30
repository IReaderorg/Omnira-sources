use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SECTION: Select<'static> = Select {
    id: "section",
    label: "Раздел",
    options: &[
        ("Все", ""),
        ("Комиксы", "Comics"),
        ("Манга", "Manga"),
        ("Авторские комиксы", "Acomics"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("Популярность", "rating"),
        ("Дата обновления", "date"),
        ("Просмотры", "news_read"),
        ("Рейтинг", "d.multirating"),
        ("Комментарии", "comm_num"),
        ("Дата выпуска", "releaseDate"),
        ("Алфавит", "title"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "Порядок",
    options: &[("По убыванию", "desc"), ("По возрастанию", "asc")],
};
const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Название",
    options: &[("Оригинал", "original"), ("Русское", "ru")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SECTION.definition(),
        SORT.definition(),
        DIRECTION.definition(),
        LANGUAGE.definition(),
        FilterDef::Text {
            id: "characters".into(),
            label: "Персонаж".into(),
        },
        FilterDef::Text {
            id: "rating".into(),
            label: "Рейтинг (от:до)".into(),
        },
        FilterDef::Text {
            id: "year".into(),
            label: "Год (от:до)".into(),
        },
        FilterDef::Text {
            id: "include".into(),
            label: "Фильтр +".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Фильтр −".into(),
        },
    ]
}

const EXCLUDED: &[(&str, &[&str])] = &[
    ("!cat", &["81"]),
    ("e.age", &["18+", "16+"]),
    ("v.genre", &["Эротика"]),
    (
        "v.genremanga",
        &[
            "Яой",
            "Юри",
            "Этти",
            "Эротика",
            "Сёнэн-ай",
            "Сёдзё-ай",
            "Омегаверс",
            "Бара",
            "Мужская беременность",
        ],
    ),
    ("v.tags", &["ЛГБТ"]),
];

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path).map(|_| ())
}

fn post(raw: &str) -> ResultOf<&str> {
    let last = raw
        .split(['?', '#'])
        .next()
        .ok_or(BAD)?
        .rsplit('/')
        .next()
        .ok_or(BAD)?;
    decimal(last.split('-').next().ok_or(BAD)?)
}

fn archive(mode: &str, filters: &[FilterValue], page: &str) -> ResultOf<Node> {
    let section = SECTION.selected(filters)?.unwrap_or("");
    let year = match section {
        "Comics" => "year",
        "Acomics" => "yearacomics",
        _ => "yearmanga",
    };
    let mut params = std::collections::BTreeMap::<String, Vec<String>>::new();
    for (name, values) in EXCLUDED {
        params.insert(
            name.to_string(),
            values.iter().map(|v| v.to_string()).collect(),
        );
    }
    if !section.is_empty() {
        params.insert("comicsormanga".into(), vec![section.to_owned()]);
    }
    let character = filter_text(filters, "characters");
    if !character.is_empty() {
        params.insert("characters".into(), vec![character.to_owned()]);
    }
    for (key, field, max) in [("rating", "multirating", 10.0), ("year", year, 9999.0)] {
        let raw = filter_text(filters, key);
        if raw.is_empty() {
            continue;
        }
        let (a, b) = raw.split_once(':').unwrap_or((raw, ""));
        let bound = |s: &str, default: f64| -> ResultOf<f64> {
            if s.is_empty() {
                return Ok(default);
            }
            s.parse::<f64>()
                .ok()
                .filter(|n| (0.0..=max).contains(n))
                .ok_or_else(|| UNSUPPORTED.into())
        };
        params.insert(
            format!("r.{field}"),
            vec![format!("{};{}", bound(a, 0.)?, bound(b, max)?)],
        );
    }
    let choices = [
        ("include", filter_text(filters, "include")),
        ("exclude", filter_text(filters, "exclude")),
    ];
    if choices.iter().any(|(_, terms)| !terms.is_empty()) {
        let doc = document(&format!("{SITE}/filter-po-parametram.html"))?;
        for (key, terms) in choices {
            for term in terms.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let mut found = false;
                for form in doc.select("form[data-dlefilter]")? {
                    if !section.is_empty()
                        && attr(&form, "input[name=comicsormanga]", "value")?.as_deref()
                            != Some(section)
                    {
                        continue;
                    }
                    for el in form.select("select[multiple][name]")? {
                        let name = el.attr("name").ok_or(BAD)?;
                        if name.starts_with("v.")
                            || name.starts_with('!')
                            || !name
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"._".contains(&b))
                        {
                            continue;
                        }
                        if let Some(option) =
                            el.select("option")?.into_iter().find(|a| a.text() == term)
                        {
                            let value = option.attr("value").ok_or(BAD)?;
                            let param = if key == "include" {
                                name
                            } else if name == "o.cat" {
                                "!cat".into()
                            } else {
                                format!("v.{name}")
                            };
                            params.entry(param).or_default().push(value);
                            found = true;
                            break;
                        }
                    }
                    if found {
                        break;
                    }
                }
                if !found {
                    return Err(UNSUPPORTED.into());
                }
            }
        }
    }
    let mut url = format!("{SITE}/f/");
    for (name, values) in params {
        let encoded = values
            .iter()
            .map(|v| {
                encode(&v.replace(' ', "+"))
                    .replace("%2B", "+")
                    .replace("%3B", ";")
            })
            .collect::<Vec<_>>();
        url.push_str(&format!("{name}={}/", encoded.join(",")));
    }
    let sort = if mode == "latest" {
        "date"
    } else {
        SORT.selected(filters)?.unwrap_or("rating")
    };
    let field = if sort == "releaseDate" {
        format!("d.{year}")
    } else {
        sort.into()
    };
    let order = DIRECTION.selected(filters)?.unwrap_or("desc");
    xhr_document(&format!("{url}sort={field}/order={order}/{page}"))
}

fn article(id: &str) -> ResultOf<Node> {
    document(&format!("{SITE}/index.php?newsid={}", decimal(id)?))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://webofcomics.com/"))
    {
        let id = post(raw)?;
        if raw.starts_with("readcomics/") {
            let link = attr(&article(id)?, ".topmenureturn", "href")?.ok_or(BAD)?;
            return Ok(one_book(details(post(&link)?)?));
        }
        if !matches!(raw.split('/').next(), Some("comics" | "manga" | "acomics")) {
            return Err(DENIED.into());
        }
        return Ok(one_book(details(id)?));
    }
    let page = if n == 1 {
        String::new()
    } else {
        format!("page/{n}/")
    };
    let doc = if q.is_empty() {
        archive(mode, filters, &page)?
    } else {
        if q.chars().count() < 3 {
            return Err(UNSUPPORTED.into());
        }
        document(&format!("{SITE}/search/{}/{page}", encode(q.trim())))?
    };
    let russian = LANGUAGE.selected(filters)? == Some("ru");
    let mut books = vec![];
    for card in doc.select(".movie-item")? {
        let a = card.select_first("a.movie-title")?.ok_or(BAD)?;
        let link = a.attr("href").ok_or(BAD)?;
        let ru = field(&a, "div")?.unwrap_or_default();
        let name = if russian && !ru.is_empty() {
            ru
        } else {
            a.text().trim_end_matches(&ru).trim().into()
        };
        let src = attr(&card, ".movie-img img", "data-src")?.map(|s| s.replace("/thumbs/", "/"));
        books.push(book(post(&link)?, &name, src.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(".pnext a")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = article(path)?;
    let mut people = vec![];
    let mut genres = vec![];
    let mut status = None;
    for a in doc.select(".mi-item a[href*='/xfsearch/'], .fullmobhead a[href*='/xfsearch/']")? {
        let link = a.attr("href").ok_or(BAD)?;
        let name = link
            .split_once("/xfsearch/")
            .ok_or(BAD)?
            .1
            .split('/')
            .next()
            .ok_or(BAD)?;
        match name.trim_end_matches("manga").trim_end_matches("acomics") {
            "author" | "artist" => people.push(a.text()),
            "type" | "genre" | "tags" => genres.push(a.text()),
            "translatestatus" | "status" => status = Some(a.text()),
            _ => {}
        }
    }
    let src =
        attr(&doc, ".m-img img, .fullmobhead img", "data-src")?.map(|s| s.replace("/thumbs/", "/"));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "h1")?.or(field(&doc, "h2")?).ok_or(BAD)?,
        genres,
        status,
        author: (!people.is_empty()).then(|| people.join(", ")),
        cover_url: cover(src.as_deref()),
        description: field(&doc, ".m-desc .slice-this")?.filter(|s| s != "Описание отсутствует."),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let doc = article(path)?;
    let mut chapters = vec![];
    for a in doc
        .select(".linkstocomics a.forfastnavigation, .linkstocomics a.forfastnavigationALT")?
        .into_iter()
        .rev()
    {
        let link = a.attr("href").ok_or(BAD)?;
        let label = a.text();
        let translators = label
            .split(" - Перевод: ")
            .skip(1)
            .collect::<Vec<_>>()
            .join(", ");
        let mut name = label.clone();
        let mut number = None;
        if let Some((volume, rest)) = label.split_once(". гл. ")
            && volume.parse::<u32>().is_ok()
        {
            name = format!("Том {volume}. Глава {rest}");
            number = rest.split_whitespace().next().and_then(|s| s.parse().ok());
        }
        let item = chapter(path, post(&link)?, &name, number)?;
        publication.credit(&item, Some(&translators));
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

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = article(id)?;
    let mut urls = vec![];
    for img in doc.select("#comics img[data-src]")? {
        urls.push(image(SITE, &img.attr("data-src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
