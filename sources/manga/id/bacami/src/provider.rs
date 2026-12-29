use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", "all"),
        ("Action", "action-2"),
        ("Adult", "adult"),
        ("Adventure", "adventure"),
        ("Apocalypse", "apocalypse"),
        ("Comedy", "comedy"),
        (
            "Comedy Mystery Romance Slice Of Life Supernatural",
            "comedy-mystery-romance-slice-of-life-supernatural",
        ),
        (
            "Comedy Romance Slice Of Life",
            "comedy-romance-slice-of-life",
        ),
        ("Cooking", "cooking"),
        ("Crime", "crime"),
        ("Cultivation", "cultivation"),
        ("Demons", "demons"),
        ("Doujinshi", "doujinshi"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Furry", "furry"),
        ("Game", "game"),
        ("Gender Bender", "gender-bender"),
        ("Genius", "genius"),
        ("Gore", "gore"),
        ("Harem", "harem"),
        ("Hentai", "hentai"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Long Strip", "long-strip"),
        ("Love Polygon", "love-polygon"),
        ("Magic", "magic"),
        ("Magical Girl", "magical-girl"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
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
        ("Mystery Shounen", "mystery-shounen"),
        ("Mythology", "mythology"),
        ("One Shot", "one-shot"),
        ("Oneshot", "oneshot"),
        ("Parody", "parody"),
        ("Philosophical", "philosophical"),
        ("Police", "police"),
        ("Post-Apocalyptic", "post-apocalyptic"),
        ("Psychological", "psychological"),
        ("Rebirth", "rebirth"),
        ("Reincarnation", "reincarnation"),
        ("Romance", "romance"),
        ("Romantic Subtext", "romantic-subtext"),
        ("Samurai", "samurai"),
        ("School", "school"),
        ("School Life", "school-life"),
        ("Sci-fi", "sci-fi"),
        ("Seinen", "seinen"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shounen", "shounen"),
        ("Shounen Ai", "shounen-ai"),
        ("Slice of Life", "slice-of-life"),
        ("Smut", "smut"),
        ("Space", "space"),
        ("Sports", "sports"),
        ("Superhero", "superhero"),
        ("Supernatural", "supernatural"),
        ("Super Power", "super-power"),
        ("Survival", "survival"),
        ("Suspense", "suspense"),
        ("System", "system"),
        ("Team Sports", "team-sports"),
        ("Thriller", "thriller"),
        ("Time Travel", "time-travel"),
        ("Tragedy", "tragedy"),
        ("Urban", "urban"),
        ("Urban Fantasy", "urban-fantasy"),
        ("Vampire", "vampire"),
        ("Video Game", "video-game"),
        ("Villainess", "villainess"),
        ("Visual Arts", "visual-arts"),
        ("Webtoon", "webtoon"),
        ("Webtoons", "webtoons"),
        ("Wuxia", "wuxia"),
        ("Yaoi", "yaoi"),
        ("Yuri", "yuri"),
        ("Zombies", "zombies"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", "all"),
        ("Hot", "hot"),
        ("Project", "project"),
        ("Completed", "tamat"),
    ],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Type",
    options: &[
        ("All", "all"),
        ("Manga", "manga"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
    ],
};
const ORDERBY: Select<'static> = Select {
    id: "orderby",
    label: "Order By",
    options: &[
        ("Latest Updates", "latest"),
        ("Alphabetical", "name"),
        ("Score", "score"),
    ],
};
const NEW: Select<'static> = Select {
    id: "new",
    label: "Komik Baru",
    options: &[("Semua", ""), ("Komik Baru", "new")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        GENRE.definition(),
        STATUS.definition(),
        KIND.definition(),
        ORDERBY.definition(),
        NEW.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "komik/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/")) {
        let mut path = local_path(q)?;
        if !path.starts_with("komik/") {
            let doc = document(&format!("{SITE}/{path}"))?;
            let link = doc.select_first("div.allc a[href*='/komik/'], a.midall[href*='/komik/'], .breadcrumb a[href*='/komik/']")?.ok_or(BAD)?;
            path = href(&link)?;
        }
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut route = match mode {
        "popular" => "custom-search/orderby/score".to_owned(),
        "latest" => "custom-search/orderby/latest".to_owned(),
        _ if !q.is_empty() => format!("search/{}", encode(q)),
        _ if NEW.selected(filters)? == Some("new") => "komik-baru".to_owned(),
        _ => {
            let mut path = "custom-search".to_owned();
            for (param, select) in [
                ("genre", GENRE),
                ("status", STATUS),
                ("type", KIND),
                ("orderby", ORDERBY),
            ] {
                if let Some(slug) = select
                    .selected(filters)?
                    .filter(|s| !matches!(*s, "all" | "latest" | ""))
                {
                    path.push_str(&format!("/{param}/{slug}"));
                }
            }
            path
        }
    };
    if n > 1 {
        route.push_str(&format!("/page/{n}"));
    }
    let doc = document(&format!("{SITE}/{route}"))?;
    let mut books = vec![];
    for card in doc.select("article.genre-card")? {
        let a = card.select_first("div.genre-cover > a")?.ok_or(BAD)?;
        let path = href(&a)?;
        validate(&path)?;
        let poster = attr(&a, "img", "data-src")?.or(attr(&a, "img", "src")?);
        books.push(book(
            &path,
            &field(&card, "div.genre-info > a")?.ok_or(BAD)?,
            poster.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("div.paginate a.next.page-numbers")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let main = doc
        .select_first("#komik > section.manga-content")?
        .ok_or(BAD)?;
    let mut author = None;
    for row in main.select(".info-item")? {
        if row.text().contains("Author") {
            author = field(&row, ".info-value")?;
        }
    }
    let status = if doc.select_first(".hot-tag, .project-tag")?.is_some() {
        Some("Ongoing".into())
    } else if doc.select_first(".tamat-tag")?.is_some() {
        Some("Completed".into())
    } else {
        None
    };
    let img = "figure .image-wrap img";
    Ok(BookDetails {
        key,
        title: field(&main, "header > h1")?
            .ok_or(BAD)?
            .trim_end_matches("Bahasa Indonesia")
            .trim()
            .into(),
        author: author.or(field(
            &main,
            "div > div > div:nth-child(3) > span.info-value",
        )?),
        status,
        description: field(&main, "p.manga-description")?,
        genres: main
            .select("nav > span > a")?
            .iter()
            .map(|a| a.text())
            .collect(),
        cover_url: cover(
            attr(&main, img, "data-src")?
                .or(attr(&main, img, "src")?)
                .as_deref(),
        ),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for link in doc.select("ol.chapter-list > li a.ch-link")? {
        let text = link.text();
        let clean = text.split_once('–').map_or(text.as_str(), |v| v.1);
        let clean = clean.split_once('-').map_or(clean, |v| v.1).trim();
        let name = if clean.is_empty() { &text } else { clean };
        let number = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .windows(2)
            .find_map(|pair| {
                if pair[0].eq_ignore_ascii_case("Chapter") || pair[0].eq_ignore_ascii_case("Ch.") {
                    pair[1].parse().ok()
                } else {
                    None
                }
            });
        chapters.push(chapter(path, &href(&link)?, name, number)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    for script in doc.select("script")? {
        let text = script.outer_html();
        let Some((_, tail)) = text.split_once("imageUrls:") else {
            continue;
        };
        let pages = serde_json::Deserializer::from_str(tail.trim_start())
            .into_iter::<Vec<String>>()
            .next()
            .ok_or(BAD)?
            .map_err(|_| BAD)?;
        let urls = pages
            .iter()
            .map(|s| image(SITE, s))
            .collect::<ResultOf<Vec<_>>>()?;
        return Ok(Images::Direct(urls));
    }
    Err(BAD.into())
}
