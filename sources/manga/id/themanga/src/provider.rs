use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("4-Koma", "4-koma"),
        ("Action", "action"),
        ("Adult", "adult"),
        ("Adventure", "adventure"),
        ("Aliens", "aliens"),
        ("Animals", "animals"),
        ("Anthology", "anthology"),
        ("Comedy", "comedy"),
        ("Cooking", "cooking"),
        ("Crime", "crime"),
        ("Crossdressing", "crossdressing"),
        ("Delinquents", "delinquents"),
        ("Demon", "demon"),
        ("Demons", "demons"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Game", "game"),
        ("Gender Bender", "gender-bender"),
        ("Genderswap", "genderswap"),
        ("Ghosts", "ghosts"),
        ("Gore", "gore"),
        ("Gyaru", "gyaru"),
        ("Harem", "harem"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Incest", "incest"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Mafia", "mafia"),
        ("Magic", "magic"),
        ("Magical Girls", "magical-girls"),
        ("Martial Art", "martial-art"),
        ("Martial Arts", "martial-arts"),
        ("Mature", "mature"),
        ("Mecha", "mecha"),
        ("Medical", "medical"),
        ("Military", "military"),
        ("Monster", "monster"),
        ("Monster Girls", "monster-girls"),
        ("Monsters", "monsters"),
        ("Music", "music"),
        ("Mystery", "mystery"),
        ("Ninja", "ninja"),
        ("Office Workers", "office-workers"),
        ("Oneshot", "oneshot"),
        ("Philosophical", "philosophical"),
        ("Police", "police"),
        ("Psychological", "psychological"),
        ("Regression", "regression"),
        ("Reincarnation", "reincarnation"),
        ("Reverse Harem", "reverse-harem"),
        ("Romance", "romance"),
        ("Samurai", "samurai"),
        ("School", "school"),
        ("School Life", "school-life"),
        ("Sci-Fi", "sci-fi"),
        ("Seinen", "seinen"),
        ("Sexual Violence", "sexual-violence"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shounen", "shounen"),
        ("Slice of Life", "slice-of-life"),
        ("Smut", "smut"),
        ("Sports", "sports"),
        ("Super Power", "super-power"),
        ("Supernatural", "supernatural"),
        ("Survival", "survival"),
        ("Suspense", "suspense"),
        ("System", "system"),
        ("Thriller", "thriller"),
        ("Time Travel", "time-travel"),
        ("Tragedy", "tragedy"),
        ("Urban", "urban"),
        ("Vampire", "vampire"),
        ("Video Games", "video-games"),
        ("Villainess", "villainess"),
        ("Virtual Reality", "virtual-reality"),
        ("Web Comic", "web-comic"),
        ("Webtoons", "webtoons"),
        ("Yuri", "yuri"),
        ("Zombies", "zombies"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        STATUS.definition(),
        GENRE.definition(),
        FilterDef::Text {
            id: "rating_min".into(),
            label: "Minimum Rating".into(),
        },
        FilterDef::Text {
            id: "year".into(),
            label: "Year".into(),
        },
        FilterDef::Text {
            id: "author".into(),
            label: "Author".into(),
        },
        FilterDef::Text {
            id: "artist".into(),
            label: "Artist".into(),
        },
        FilterDef::Text {
            id: "type".into(),
            label: "Type".into(),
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
    let url = match mode {
        "popular" => format!("{SITE}/?q=&sort=popular&page={n}"),
        "latest" => format!("{SITE}/?q=&sort=latest_update&page={n}"),
        _ => {
            let mut url = format!("{SITE}/explore?q={}&page={n}", encode(q));
            for opt in [STATUS, GENRE] {
                if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                    url.push_str(&format!("&{}={}", opt.id, encode(value)));
                }
            }
            for key in ["rating_min", "year", "author", "artist", "type"] {
                let value = filter_text(filters, key);
                if !value.is_empty() {
                    url.push_str(&format!("&{key}={}", encode(value)));
                }
            }
            url
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for a in doc.select("a.card, a.manga-card")? {
        let Some(title) = field(&a, ".card-title")? else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(&path, &title, attr(&a, "img", "src")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first(".explore-pagination__btn[rel=next], a[rel=next]")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&format!("{key}?all=1"))?;
    let mut people = vec![];
    let mut genres: Vec<_> = doc
        .select(".meta-pill-row .meta-pill")?
        .iter()
        .map(|el| el.text())
        .collect();
    for row in doc.select("*:has(> .meta-item-label + .meta-item-value)")? {
        let children = row.select(":scope > .meta-item-label, :scope > .meta-item-value")?;
        for pair in children.as_chunks::<2>().0 {
            match pair[0].text().as_str() {
                "Author" | "Artist" => people.push(pair[1].text()),
                "Type" => genres.push(pair[1].text()),
                _ => {}
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, ".hero-title")?.ok_or(BAD)?,
        genres,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: field(&doc, ".hero-status-badge")?,
        description: field(&doc, ".synopsis-text")?,
        cover_url: cover(attr(&doc, ".hero-cover img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}?all=1"))?;
    let mut chapters = vec![];
    for row in doc.select(".chapter-row")? {
        let id = local_path(&row.attr("data-href").ok_or(BAD)?)?;
        let title = field(&row, ".chapter-title")?.ok_or(BAD)?;
        chapters.push(chapter(path, &id, &title, None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    if id.contains("/chapter/") {
        return linked_images(id, "img.page-img", &["src"], false);
    }
    let work = path.trim_end_matches('/');
    let number = id
        .trim_end_matches('/')
        .strip_prefix(&format!("{work}/chapter-"))
        .ok_or(DENIED)?
        .replace('-', ".");
    let normalized = if let Some((whole, fraction)) = number.split_once('.') {
        decimal(whole)?;
        decimal(fraction)?;
        format!("{whole}.{fraction:0<2}")
    } else {
        format!("{}.00", decimal(&number)?)
    };
    linked_images(
        &format!("{work}/chapter/{normalized}"),
        "img.page-img",
        &["src"],
        false,
    )
}
