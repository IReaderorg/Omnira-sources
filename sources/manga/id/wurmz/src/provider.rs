use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Urutkan",
    options: &[
        ("Update Terbaru", "update"),
        ("Komik Baru", "new"),
        ("Terlama", "old"),
        ("Populer Hari Ini", "popular_today"),
        ("Populer 3 Hari", "popular_3d"),
        ("Populer 7 Hari", "popular_7d"),
        ("Populer 1 Bulan", "popular_30d"),
        ("Populer Sepanjang Masa", "popular_all"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tipe",
    options: &[
        ("Semua Tipe", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua Status", ""),
        ("Ongoing", "ongoing"),
        ("Tamat", "tamat"),
        ("Hiatus", "hiatus"),
        ("Drop", "drop"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("Semua Genre", ""),
        ("18+", "18+"),
        ("4-Koma", "4-Koma"),
        ("Action", "Action"),
        ("Adaptation", "Adaptation"),
        ("Adventure", "Adventure"),
        ("Age Gap", "Age Gap"),
        ("Aliens", "Aliens"),
        ("Animals", "Animals"),
        ("Anthology", "Anthology"),
        ("BDSM", "BDSM"),
        ("Beasts", "Beasts"),
        ("Bloody", "Bloody"),
        ("Bodyswap", "Bodyswap"),
        ("Boys", "Boys"),
        ("Cheating", "Cheating"),
        ("Childhood Friends", "Childhood Friends"),
        ("College Life", "College Life"),
        ("Comedy", "Comedy"),
        ("Cooking", "Cooking"),
        ("Crime", "Crime"),
        ("Crossdressing", "Crossdressing"),
        ("Cunnilingus", "Cunnilingus"),
        ("Delinguents", "Delinguents"),
        ("Dementia", "Dementia"),
        ("Demons", "Demons"),
        ("Doujinshi", "Doujinshi"),
        ("Drama", "Drama"),
        ("Dungeons", "Dungeons"),
        ("Ecchi", "Ecchi"),
        ("Fantasy", "Fantasy"),
        ("Femdom", "Femdom"),
        ("Fetish", "Fetish"),
        ("Game", "Game"),
        ("Gender Bender", "Gender Bender"),
        ("Ghosts", "Ghosts"),
        ("Girls", "Girls"),
        ("Gore", "Gore"),
        ("Guideverse", "Guideverse"),
        ("Gyaru", "Gyaru"),
        ("Harem", "Harem"),
        ("Hentai", "Hentai"),
        ("Historical", "Historical"),
        ("Horror", "Horror"),
        ("Incest", "Incest"),
        ("Infidelity", "Infidelity"),
        ("Isekai", "Isekai"),
        ("Josei", "Josei"),
        ("Kids", "Kids"),
        ("Mafia", "Mafia"),
        ("Magic", "Magic"),
        ("Martial Art", "Martial Art"),
        ("Mature", "Mature"),
        ("Mecha", "Mecha"),
        ("Medical", "Medical"),
        ("Milf", "Milf"),
        ("Military", "Military"),
        ("Monsters", "Monsters"),
        ("Music", "Music"),
        ("Mystery", "Mystery"),
        ("NTR", "NTR"),
        ("Nakadashi", "Nakadashi"),
        ("Ninja", "Ninja"),
        ("Non-human", "Non-human"),
        ("Office Workers", "Office Workers"),
        ("Omegaverse", "Omegaverse"),
        ("One Shot", "One Shot"),
        ("Parodi", "Parodi"),
        ("Philosophical", "Philosophical"),
        ("Police", "Police"),
        ("Post-Apocalyptic", "Post-Apocalyptic"),
        ("Project", "Project"),
        ("Psychological", "Psychological"),
        ("Regression", "Regression"),
        ("Reincarnation", "Reincarnation"),
        ("Revenge", "Revenge"),
        ("Reverse Harem", "Reverse Harem"),
        ("Reverse Isekai", "Reverse Isekai"),
        ("Romance", "Romance"),
        ("Royal Family", "Royal Family"),
        ("Royalty", "Royalty"),
        ("Samurai", "Samurai"),
        ("School", "School"),
        ("Sci-fi", "Sci-fi"),
        ("Seinen", "Seinen"),
        ("Shoujo", "Shoujo"),
        ("Shoujo Ai", "Shoujo Ai"),
        ("Shounen", "Shounen"),
        ("Shounen Ai", "Shounen Ai"),
        ("Showbiz", "Showbiz"),
        ("Slice of Life", "Slice of Life"),
        ("Sport", "Sport"),
        ("Super Power", "Super Power"),
        ("Supernatural", "Supernatural"),
        ("Survival", "Survival"),
        ("System", "System"),
        ("Thriller", "Thriller"),
        ("Time Travel", "Time Travel"),
        ("Tragedy", "Tragedy"),
        ("Transmigration", "Transmigration"),
        ("Vampire", "Vampire"),
        ("Villain", "Villain"),
        ("Villainess", "Villainess"),
        ("Violence", "Violence"),
        ("Virtual Reality", "Virtual Reality"),
        ("Webtoons", "Webtoons"),
        ("Yakuzas", "Yakuzas"),
        ("Yaoi", "Yaoi"),
        ("Yuri", "Yuri"),
        ("Zombies", "Zombies"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        TYPE.definition(),
        STATUS.definition(),
        GENRE.definition(),
    ]
}

use crate::next::{Models, flight};

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.starts_with("detail/") || path.split('/').count() != 3 || local_path(path)? != path {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q
        .strip_prefix(&format!("{SITE}/"))
        .or_else(|| q.strip_prefix("https://www.wurmz.net/"))
    {
        let path = link
            .split(['?', '#'])
            .next()
            .ok_or(BAD)?
            .split('/')
            .take(3)
            .collect::<Vec<_>>()
            .join("/");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let query = match mode {
        "latest" => format!("sort=update&page={n}"),
        "popular" => format!("sort=popular_all&page={n}"),
        _ => {
            let mut args = vec![];
            if !q.is_empty() {
                args.push(format!("q={}", encode(q)));
            }
            if n > 1 {
                args.push(format!("page={n}"));
            }
            args.push(format!(
                "sort={}",
                SORT.selected(filters)?.unwrap_or("update")
            ));
            for opt in [TYPE, STATUS, GENRE] {
                if let Some(value) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                    args.push(format!("{}={}", opt.id, encode(value)));
                }
            }
            args.join("&")
        }
    };
    let doc = document(&format!("{SITE}/semua-komik?{query}"))?;
    let mut books = vec![];
    for card in doc.select("article.comic-card")? {
        let Some(a) = card.select_first("a[href*='/detail/']")? else {
            continue;
        };
        let Some(title) = field(&card, "h2")?.or_else(|| a.attr("aria-label")) else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(&path, &title, attr(&card, "img", "src")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select("a")?
            .iter()
            .any(|a| a.text().contains("Berikutnya")),
    })
}

fn components(path: &str) -> ResultOf<String> {
    component_data(&format!("{SITE}/{path}?_rsc="))
}

fn series(body: &str) -> ResultOf<Value> {
    if let Ok(v) = flight(body, |v| v["@type"] == "ComicSeries") {
        return Ok(v);
    }
    if let Ok(v) = flight(body, |v| {
        v["dangerouslySetInnerHTML"]["__html"]
            .as_str()
            .is_some_and(|s| s.contains("ComicSeries"))
    }) {
        return serde_json::from_str(required(&v["dangerouslySetInnerHTML"]["__html"])?)
            .map_err(|_| BAD.into());
    }
    let offset = body
        .find(r#"{"@context":"https://schema.org","@type":"ComicSeries""#)
        .ok_or(BAD)?;
    serde_json::Deserializer::from_str(&body[offset..])
        .into_iter::<Value>()
        .next()
        .ok_or(BAD)?
        .map_err(|_| BAD.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let body = components(path)?;
    let v = series(&body)?;
    let status = flight(&body, |s| s["className"] == "status-badge")
        .ok()
        .and_then(|s| s["children"].as_str().map(str::to_owned));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&v["name"])?.into(),
        author: v["author"]["name"].as_str().map(str::to_owned),
        status,
        genres: v["genre"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        cover_url: cover(v["image"].as_str()),
        description: v["description"].as_str().map(str::to_owned),
    })
}

fn calendar_label(raw: &str) -> Option<String> {
    let mut words = raw.split_whitespace();
    let day = words.next()?.parse::<u8>().ok()?;
    let name = words.next()?.to_lowercase();
    let year = words.next()?;
    if words.next().is_some() || year.len() != 4 || !year.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let month = [
        "jan", "feb", "mar", "apr", "mei", "jun", "jul", "agu", "sep", "okt", "nov", "des",
    ]
    .iter()
    .position(|&word| word == name)?
        + 1;
    Some(format!("{year}-{month:02}-{day:02}T00:00:00+07:00"))
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let body = components(path)?;
    let models = Models::parse(&body)?;
    let v = models.select(|s| s.get("chapters").is_some())?.ok_or(BAD)?;
    let publication = Publication {
        title: series(&body)
            .ok()
            .and_then(|data| data["name"].as_str().map(str::to_owned)),
        ..Publication::default()
    };
    let slug = v["sourceSlug"]
        .as_str()
        .unwrap_or(path.strip_prefix("detail/").ok_or(BAD)?);
    let mut chapters = vec![];
    for row in array(&v["chapters"])? {
        let label = required(&row["chapter_label"])?;
        work_path(label, "")?;
        let route = format!("detail/{slug}/chapter/{label}");
        let id = local_path(&route)?;
        if id != route {
            return Err(DENIED.into());
        }
        chapters.push(chapter(
            path,
            &id,
            &format!("Chapter {label}"),
            row["chapter_sort"].as_f64().map(|v| v as f32),
        )?);
    }
    if let Some(first) = chapters.first_mut()
        && let Some(labels) = models.select(|row| {
            row.as_array().is_some_and(|items| {
                items
                    .windows(2)
                    .any(|pair| pair[0].as_str().is_some_and(|s| s.trim() == "Diperbarui"))
            })
        })?
        && let Some(date) = array(&labels)?.windows(2).find_map(|pair| {
            (pair[0].as_str()?.trim() == "Diperbarui").then_some(())?;
            calendar_label(pair[1].as_str()?)
        })
    {
        upload_dates(std::slice::from_mut(first), &[date]);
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
    let body = components(id)?;
    let v = Models::parse(&body)?
        .select(|s| s.get("images").is_some())?
        .ok_or(BAD)?;
    Ok(Images::Direct(
        array(&v["images"])?
            .iter()
            .map(|url| image(SITE, required(url)?))
            .collect::<ResultOf<_>>()?,
    ))
}
