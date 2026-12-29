//! Keiyoushi Origines.kt and registered HentaiOrigines genre labels.
use crate::{SITE, reader::*};
use omnira_source_sdk::{
    host::http, simple::encode_query_component as encode, templates::catalog::Select,
};

const ORIGINS: Select<'static> = Select {
    id: "origins",
    label: "Origine",
    options: &[
        ("Tous", ""),
        ("Doujinshi", "doujinshi"),
        ("Pornhwa", "pornhwa"),
        ("Pornhua", "pornhua"),
        ("Hentai", "hentai"),
    ],
};
const GENRES: Select<'static> = Select {
    id: "genres",
    label: "Genres",
    options: &[
        ("Tous", ""),
        ("Action", "action"),
        ("Alien", "alien"),
        ("Alpha", "alpha"),
        ("Amitié", "amitie"),
        ("Art martiaux", "art-martiaux"),
        ("Aventure", "aventure"),
        ("Belle-mère", "belle-mere"),
        ("Boy's Love", "yaoi"),
        ("Campus", "campus"),
        ("Comédie", "comedie"),
        ("Domination", "domination"),
        ("Drame", "drame"),
        ("Démon", "demon"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Futanari", "futanari"),
        ("Furry", "furry"),
        ("Fétichisme", "fetichisme"),
        ("Gallerie", "gallerie"),
        ("Gangster", "gangster"),
        ("Gofast", "gofast"),
        ("Gore", "gore"),
        ("Guideverse", "guideverse"),
        ("Hardcore", "hardcore"),
        ("Harem", "harem"),
        ("Historique", "historique"),
        ("Horreur", "horreur"),
        ("Humiliation", "humiliation"),
        ("Inceste", "inceste"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Loli", "loli"),
        ("Love", "love"),
        ("Magie", "magie"),
        ("Mature", "mature"),
        ("Milf", "milf"),
        ("Mini-série", "mini-serie"),
        ("Monsters girls", "monsters-girls"),
        ("Ntr", "ntr"),
        ("Office", "office"),
        ("Omégaverse", "omegaverse"),
        ("Oneshot", "oneshot"),
        ("Parodie", "parodie"),
        ("Professeur", "professeur"),
        ("Psychologie", "psychologie"),
        ("Rape", "rape"),
        ("Romance", "romance"),
        ("Réincarnation", "reincarnation"),
        ("School life", "school-life"),
        ("Sci-fi", "sci-fi"),
        ("Shonen-ai", "shonen-ai"),
        ("Slice of life", "slice-of-life"),
        ("Smut", "smut"),
        ("Soft", "soft"),
        ("Sport", "sport"),
        ("Surnaturel", "surnaturel"),
        ("Tomgirl", "tomgirl"),
        ("Tragédie", "tragedie"),
        ("Triangle amoureux", "triangle-amoureux"),
        ("Uncensored", "uncensored"),
        ("Yuri", "yuri"),
    ],
};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Trier par",
    options: &[
        ("Récents", "recents"),
        ("Populaire", "populaire"),
        ("Mieux notés", "notes"),
        ("A → Z", "az"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Statut",
    options: &[
        ("Tous", "tous"),
        ("En cours", "en-cours"),
        ("Terminé", "termine"),
    ],
};
const RATING: Select<'static> = Select {
    id: "rating",
    label: "Note minimum",
    options: &[
        ("Toutes", "0"),
        ("1 étoile et plus", "1"),
        ("2 étoiles et plus", "2"),
        ("3 étoiles et plus", "3"),
        ("4 étoiles et plus", "4"),
        ("5 étoiles", "5"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        ORIGINS.definition(),
        GENRES.definition(),
        STATUS.definition(),
        RATING.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "min".into(),
            label: "Chapitres (min)".into(),
        },
        FilterDef::Text {
            id: "max".into(),
            label: "Chapitres (max)".into(),
        },
    ]
}

fn slug(s: &str) -> ResultOf<&str> {
    if s.is_empty() || s.len() > 240 || !s.chars().all(|c| c.is_alphanumeric() || "-_".contains(c))
    {
        return Err(DENIED.into());
    }
    Ok(s)
}

pub fn validate(path: &str) -> ResultOf<()> {
    slug(
        path.strip_prefix("manga/")
            .and_then(|s| s.strip_suffix('/'))
            .ok_or(DENIED)?,
    )
    .map(|_| ())
}

fn local(raw: &str) -> ResultOf<&str> {
    raw.strip_prefix(SITE)
        .unwrap_or(raw)
        .strip_prefix('/')
        .ok_or_else(|| DENIED.into())
}

fn post(route: &str, body: &str) -> ResultOf<String> {
    let mut req = HostHttpRequest::post(format!("{SITE}/{route}"), body);
    req.use_cookies = false;
    req.allow_redirects = false;
    req.headers.insert(
        "Content-Type".into(),
        "application/x-www-form-urlencoded".into(),
    );
    req.headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    let res = http::request(&req)?;
    if res.final_url != req.url {
        return Err(DENIED.into());
    }
    match res.status {
        200 if res.body.len() <= 2 * 1024 * 1024 => Ok(res.body),
        200 => Err(LIMIT.into()),
        401 | 403 => Err(DENIED.into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(rest) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let id = slug(rest.split('/').next().ok_or(BAD)?)?;
        if n == 1 {
            let row = details(&format!("manga/{id}/"))?;
            books.push(BookItem {
                key: row.key,
                title: row.title,
                author: row.author,
                cover_url: row.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let count = |name: &str| {
        filters
            .iter()
            .find(|f| f.id == name)
            .map(|f| f.value.trim())
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .unwrap_or("0")
    };
    let sort = SORT.selected(filters)?.unwrap_or(if mode == "popular" {
        "populaire"
    } else {
        "recents"
    });
    let form = format!(
        "action=madara_child_catalogue&s={}&genres={}&statut={}&note={}&origine={}&tri={sort}&chmin={}&chmax={}&page={n}&auteur=&artiste=&annee=",
        encode(q),
        encode(GENRES.selected(filters)?.unwrap_or_default()),
        STATUS.selected(filters)?.unwrap_or("tous"),
        RATING.selected(filters)?.unwrap_or("0"),
        encode(ORIGINS.selected(filters)?.unwrap_or_default()),
        count("min"),
        count("max")
    );
    let response: Value =
        serde_json::from_str(&post("wp-admin/admin-ajax.php", &form)?).map_err(|_| BAD)?;
    let data = &response["data"];
    let doc = Node::parse(data["html"].as_str().ok_or(BAD)?)?;
    for el in doc.select("a.ori-card")? {
        let Some(title) = el.select_first("span.ori-card-title")? else {
            continue;
        };
        let href = el.attr("href").ok_or(BAD)?;
        let path = local(&href)?;
        validate(path)?;
        let src = el.select_first("img")?.and_then(|img| img.attr("src"));
        books.push(book(path, &title.text(), src.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["more"].as_bool().unwrap_or(false),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut info = std::collections::BTreeMap::new();
    let mut label = String::new();
    for el in doc.select("div.ori-sr-infos dt, div.ori-sr-infos dd")? {
        if el.outer_html().starts_with("<dt") {
            label = el.text().to_lowercase();
        } else {
            info.insert(std::mem::take(&mut label), el.text());
        }
    }
    let src = doc
        .select_first("div.ori-sr-cover img")?
        .and_then(|el| el.attr("src"));
    let mut genres = doc
        .select("div.ori-sr-genres a.ori-sr-genre")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>();
    if let Some(kind) = info.remove("type") {
        genres.push(kind);
    }
    let description = doc
        .select("div.ori-sr-syn-texte p")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join("\n");
    Ok(BookDetails {
        key,
        title: doc.select_first("h1.ori-sr-title")?.ok_or(BAD)?.text(),
        cover_url: cover(src.as_deref()),
        author: info.remove("auteur").or_else(|| info.remove("scénario")),
        status: info.remove("statut"),
        genres,
        description: (!description.is_empty()).then_some(description),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = Node::parse(&post(&format!("{path}ajax/chapters/"), "")?)?;
        for row in doc.select("div.ori-chl-row")? {
            let link = row.select_first("a.ori-chl-corps")?.ok_or(BAD)?;
            let href = link.attr("href").ok_or(BAD)?;
            let id = slug(
                local(&href)?
                    .strip_prefix(path)
                    .ok_or(DENIED)?
                    .trim_end_matches('/'),
            )?;
            let title = row
                .select_first("span.ori-chl-nom")?
                .map(|el| el.text())
                .unwrap_or_else(|| link.text());
            chapters.push(chapter(path, id, &title, None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}{}/?style=list", slug(id)?))?;
    let mut urls = vec![];
    for img in doc.select("div.reading-content img.wp-manga-chapter-img")? {
        let src = img
            .attr("data-src")
            .or_else(|| img.attr("src"))
            .ok_or(BAD)?;
        urls.push(image(SITE, src.trim())?);
    }
    Ok(Images::Direct(urls))
}
