use crate::{API, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const TIPE: Select<'static> = Select {
    id: "tipe",
    label: "Tipe",
    options: &[
        ("Semua", ""),
        ("Manga", "manga"),
        ("Manhua", "manhua"),
        ("Manhwa", "manhwa"),
    ],
};
const ORDERBY: Select<'static> = Select {
    id: "orderby",
    label: "Order",
    options: &[
        ("Chapter Terbaru", "modified"),
        ("Komik Terbaru", "date"),
        ("Peringkat", "meta_value_num"),
        ("Acak", "rand"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre 1",
    options: &[
        ("Semua", ""),
        ("Academy", "academy"),
        ("Action", "action"),
        ("Adaptation", "adaptation"),
        ("Adult", "adult"),
        ("Adventure", "adventure"),
        ("apocalypse", "apocalypse"),
        ("Beasts", "beasts"),
        ("Blacksmith", "blacksmith"),
        ("Comedy", "comedy"),
        ("Comic", "comic"),
        ("Cooking", "cooking"),
        ("Crime", "crime"),
        ("Crossdressing", "crossdressing"),
        ("Dark Fantasy", "dark-fantasy"),
        ("Demons", "demons"),
        ("Doujinshi", "doujinshi"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Entertainment", "entertainment"),
        ("Fantasy", "fantasy"),
        ("Game", "game"),
        ("Gender Bender", "gender-bender"),
        ("Genderswap", "genderswap"),
        ("Genius", "genius"),
        ("Ghosts", "ghosts"),
        ("Gore", "gore"),
        ("Gyaru", "gyaru"),
        ("Harem", "harem"),
        ("Hentai", "hentai"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Isekai", "isekai"),
        ("Josei", "josei"),
        ("Knight", "knight"),
        ("Long Strip", "long-strip"),
        ("Magic", "magic"),
        ("Magical Girls", "magical-girls"),
        ("Manga", "manga"),
        ("Mangatoon", "mangatoon"),
        ("Manhwa", "manhwa"),
        ("Martial Art", "martial-art"),
        ("Martial Arts", "martial-arts"),
        ("Mature", "mature"),
        ("MC Rebirth", "mc-rebirth"),
        ("Mecha", "mecha"),
        ("Medical", "medical"),
        ("Military", "military"),
        ("Monster", "monster"),
        ("Monster girls", "monster-girls"),
        ("Monsters", "monsters"),
        ("Murim", "murim"),
        ("Music", "music"),
        ("Mystery", "mystery"),
        ("Office Workers", "office-workers"),
        ("One Shot", "one-shot"),
        ("Oneshot", "oneshot"),
        ("Police", "police"),
        ("Psychological", "psychological"),
        ("Regression", "regression"),
        ("Reincarnation", "reincarnation"),
        ("Revenge", "revenge"),
        ("Romance", "romance"),
        ("School", "school"),
        ("School life", "school-life"),
        ("Sci-fi", "sci-fi"),
        ("Seinen", "seinen"),
        ("Sexual Violence", "sexual-violence"),
        ("Shotacon", "shotacon"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shoujo(G)", "shoujog"),
        ("Shounen", "shounen"),
        ("Shounen Ai", "shounen-ai"),
        ("Slice of Life", "slice-of-life"),
        ("Slow Life", "slow-life"),
        ("Smut", "smut"),
        ("Sport", "sport"),
        ("Sports", "sports"),
        ("Strategy", "strategy"),
        ("Super Power", "super-power"),
        ("Supernatural", "supernatural"),
        ("Survival", "survival"),
        ("Sword Fight", "sword-fight"),
        ("Sword Master", "sword-master"),
        ("Swormanship", "swormanship"),
        ("System", "system"),
        ("Thriller", "thriller"),
        ("Tragedy", "tragedy"),
        ("Trauma", "trauma"),
        ("Vampire", "vampire"),
        ("Villainess", "villainess"),
        ("Violence", "violence"),
        ("Web Comic", "web-comic"),
        ("Webtoon", "webtoon"),
        ("Webtoons", "webtoons"),
        ("Xianxia", "xianxia"),
        ("Xuanhuan", "xuanhuan"),
        ("Yuri", "yuri"),
    ],
};
const STATUSMANGA: Select<'static> = Select {
    id: "statusmanga",
    label: "Status",
    options: &[("Semua", ""), ("Ongoing", "ongoing"), ("Tamat", "end")],
};

const GENRE2: Select<'static> = Select {
    id: "genre2",
    label: "Genre 2",
    options: GENRE.options,
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        TIPE.definition(),
        ORDERBY.definition(),
        GENRE.definition(),
        GENRE2.definition(),
        STATUSMANGA.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn page(path: &str) -> ResultOf<Node> {
    document(&format!("{SITE}/{}/", path.trim_end_matches('/')))
}

fn clean(raw: &str) -> &str {
    raw.split('?').next().unwrap_or(raw)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.starts_with(&format!("{SITE}/manga/")) {
        let path = local_path(q)?;
        validate(&path)?;
        return Ok(one_book(details(path.trim_end_matches('/'))?));
    }
    let suffix = if n > 1 {
        format!("/page/{n}")
    } else {
        String::new()
    };
    let url = match mode {
        "popular" => format!("{API}/other/hot{suffix}/?orderby=meta_value_num"),
        "latest" => format!("{API}/manga{suffix}?orderby=modified"),
        _ => {
            let mut args = vec![];
            if !q.is_empty() {
                args.push(format!("s={}", encode(q)));
            }
            for choice in [TIPE, ORDERBY, GENRE, GENRE2, STATUSMANGA] {
                if let Some(value) = choice.selected(filters)?.filter(|s| !s.is_empty()) {
                    args.push(format!("{}={}", choice.id, encode(value)));
                }
            }
            let mut url = format!("{API}/manga{suffix}");
            if !args.is_empty() {
                url.push('?');
                url.push_str(&args.join("&"));
            }
            url
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for item in doc.select("div.bge")? {
        for link in item.select("a")? {
            let Some(title) = field(&link, "h3")? else {
                continue;
            };
            let path = href(&link)?.trim_end_matches('/').to_string();
            validate(&path)?;
            let src = attr(&item, "img", "src")?;
            books.push(book(&path, &title, src.as_deref().map(clean))?);
            break;
        }
    }
    let more = books.len() >= 10 || doc.select_first("span[hx-get]")?.is_some();
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = page(path)?;
    let mut author = None;
    let mut status = None;
    let mut title = None;
    for row in doc.select("table.inftable tr")? {
        let Some(label) = field(&row, "td")? else {
            continue;
        };
        let value = field(&row, "td + td")?;
        if label.contains("Judul Indonesia") || label.contains("Judul Alternatif") {
            title = title.or(value);
        } else if label.contains("Status") {
            status = value;
        } else if label.contains("Pengarang")
            || label.contains("Komikus")
            || label.contains("Author")
        {
            author = value;
        }
    }
    let src = attr(&doc, "div.ims > img, img[itemprop='image']", "src")?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: title.ok_or(BAD)?,
        author,
        status,
        cover_url: cover(src.as_deref().map(clean)),
        description: field(&doc, "#Sinopsis > p, p.desc[itemprop='description']")?,
        genres: doc
            .select("ul.genre li.genre a span")?
            .iter()
            .map(Node::text)
            .collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        for row in page(path)?.select("#Daftar_Chapter tr")? {
            if row.select_first("td.judulseries")?.is_none() {
                continue;
            }
            let link = row.select_first("a")?.ok_or(BAD)?;
            chapters.push(chapter(path, &href(&link)?, &link.text(), None)?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{id}"))?;
    let mut urls = vec![];
    for item in doc.select("#Baca_Komik img[data-src]")? {
        let raw = item.attr("data-src").ok_or(BAD)?;
        if !raw.contains("komiku-promosi") {
            urls.push(image(SITE, &raw)?);
        }
    }
    Ok(Images::Direct(urls))
}
