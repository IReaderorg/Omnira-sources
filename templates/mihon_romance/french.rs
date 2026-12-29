//! Source-specific French corpus and static volume layouts. See guest roots.
use super::*;

pub(super) fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    let bd = MODULE == "bdplus";
    let updates = bd && mode == "latest";
    let data = if updates {
        let config: Value =
            serde_json::from_str(&need(&page(SITE)?, "script#homeCfg")?).map_err(|_| BAD)?;
        let path = route(SITE, required(&config["upd"])?)?;
        load(&format!("{SITE}/{path}"))?
    } else {
        load(&format!("{SITE}{}", CONFIG.routes[0]))?
    };
    let size = if bd { 24 } else { 36 };
    let start = (n as usize - 1) * size;
    let filter = filter_text(f, "_genre");
    let order = if mode == "search" {
        filter_text(f, "_sort")
    } else {
        mode
    };
    let mut rows = Vec::new();
    for row in array(
        &data[if updates {
            "g"
        } else if bd {
            "docs"
        } else {
            "s"
        }],
    )? {
        let (key, title, poster, terms) = if updates {
            (
                scalar(&row["s"])?,
                scalar(&row["t"])?,
                string(&row["c"]),
                String::new(),
            )
        } else if bd {
            if !filter.is_empty() && !list(&row["genres"], "").iter().any(|s| s == filter) {
                continue;
            }
            (
                scalar(&row["id"])?,
                scalar(&row["title"])?,
                string(&row["cover"]),
                format!(
                    "{} {}",
                    list(&row["alias"], "").join(" "),
                    list(&row["authors"], "").join(" ")
                ),
            )
        } else {
            let kind = row[5].as_u64().ok_or(BAD)? as usize;
            if data["types"][kind] == "webnovel" {
                continue;
            }
            if !filter.is_empty()
                && !array(&row[6])?
                    .iter()
                    .filter_map(Value::as_u64)
                    .any(|i| data["genres"][i as usize][1] == filter)
            {
                continue;
            }
            let art = string(&row[3]).and_then(|s| at(data["base"].as_str()?, &s).ok());
            (
                scalar(&row[2])?,
                scalar(&row[1])?,
                art,
                string(&row[13]).unwrap_or_default(),
            )
        };
        if !format!("{title} {terms}")
            .to_lowercase()
            .contains(&q.to_lowercase())
        {
            continue;
        }
        rows.push((key, title, poster, row));
    }
    let score = |v: &Value| -> (f64, f64) {
        let num = |x: &Value| x.as_f64().unwrap_or_default();
        if bd {
            (
                num(&v[match order {
                    "notes" => "rating",
                    "year" => "year",
                    "volumes" => "nb_tomes",
                    _ => "popularity",
                }]),
                0.0,
            )
        } else {
            match order {
                "popular" | "populaire" => (num(&v[7]), num(&v[8])),
                "notes" => (num(&v[9]), 0.0),
                _ => (num(&v[12]), 0.0),
            }
        }
    };
    if !updates {
        if order == "az" {
            rows.sort_by_key(|r| r.1.to_lowercase());
        } else {
            rows.sort_by(|a, b| {
                score(b.3)
                    .partial_cmp(&score(a.3))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
    }
    let mut books = vec![];
    for (id, title, poster, _) in rows.iter().skip(start).take(size) {
        books.push(book(clean(id)?, title, poster.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: rows.len() > start + size,
    })
}

pub(super) fn cards(url: &str) -> ResultOf<BookPage> {
    let doc = page(url)?;
    let mut books = vec![];
    if MODULE == "astralmanga" {
        for section in doc.select("div")? {
            if !field(&section, "h2")?.is_some_and(|v| v.contains("Dernières sorties")) {
                continue;
            }
            for card in section.select("h2 + div > div")? {
                for a in card.select("a[href^='/manga/']")? {
                    if a.select_first("img")?.is_some() {
                        continue;
                    }
                    let path = href(&a)?;
                    let id = path
                        .strip_prefix("manga/")
                        .ok_or(BAD)?
                        .trim_end_matches('/');
                    books.push(book(
                        clean(id)?,
                        &a.text(),
                        select(&card, "img@src")?.as_deref(),
                    )?);
                    break;
                }
            }
            if !books.is_empty() {
                break;
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    for card in doc.select("div.grid a.block.group")? {
        let path = href(&card)?;
        let id = clean(
            path.strip_prefix("serie/")
                .ok_or(BAD)?
                .trim_end_matches('/'),
        )?;
        books.push(book(
            id,
            &need(&card, "h2")?,
            Some(&format!("{SITE}/api/covers/{id}.webp")),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select("nav[aria-label=Pagination] a")?
            .iter()
            .any(|a| a.text().contains("Suivant")),
    })
}

pub(super) fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = page(&endpoint(CONFIG.details[0], path, "", 1, ""))?;
    let authors = terms(&doc, ".fh-au b")?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: need(&doc, "h1#fhT")?,
        description: field(&doc, "p.fh-lead")?,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        cover_url: cover(select(&doc, ".fh-cov img@src")?.as_deref()),
        status: None,
        genres: terms(&doc, ".fh-meta a.pill.pg")?,
    })
}

pub(super) fn volumes(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err(BAD.into());
    }
    let doc = page(&endpoint(CONFIG.details[0], path, "", 1, ""))?;
    let mut chapters = vec![];
    for row in doc.select("#tl a.tr")? {
        if !shown(&row)? {
            continue;
        }
        let id = need(&row, "@data-k")?;
        let title = [field(&row, ".tn")?, field(&row, ".tt")?]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" - ");
        chapters.push(chapter(path, &id, &title, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub(super) fn pages(id: &str) -> ResultOf<Images> {
    let path = local_path(&format!("/{id}"))?;
    if path != id {
        return Err(DENIED.into());
    }
    let url = format!("{SITE}/_converted/{path}/pages.json");
    let data = load(&url)?;
    let mut links = vec![];
    for v in array(&data["pages"])? {
        links.push(at(&url, required(&v["url"])?)?);
    }
    direct(links)
}
