use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort",
    options: &[
        ("Popularity", "views"),
        ("Rating", "rating"),
        ("Date Updated", "updated"),
        ("Date Released", "released"),
        ("Alphabetical Order", "name"),
    ],
};
const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order",
    options: &[("Descending", "DESC"), ("Ascending", "ASC")],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "continues"),
        ("Completed", "complated"),
        ("Up to date", "uptodate"),
    ],
};
const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Genre",
    options: &[
        ("All", ""),
        ("Aksiyon", "aksiyon"),
        ("Bilim Kurgu", "bilim-kurgu"),
        ("BL", "bl"),
        ("Büyü", "buyu"),
        ("Doğaüstü", "dogaustu"),
        ("Dövüş Sanatları", "dovus-sanatlari"),
        ("Dram", "dram"),
        ("Fantastik", "fantastik"),
        ("Gerilim", "gerilim"),
        ("Gizem", "gizem"),
        ("GL", "gl"),
        ("Harem", "harem"),
        ("İsekai", "isekai"),
        ("Josei", "josei"),
        ("Komedi", "komedi"),
        ("Korku", "korku"),
        ("Macera", "macera"),
        ("Manga", "manga"),
        ("Okul", "okul"),
        ("One-shot", "one-shot"),
        ("Oyun", "oyun"),
        ("Psikolojik", "pskolojik"),
        ("Reenkarnasyon", "reenkarnasyon"),
        ("Romantik", "romantik"),
        ("Seinen", "seinen"),
        ("Shoujo", "shoujo"),
        ("Shoujo Ai", "shoujo-ai"),
        ("Shounen", "shounen"),
        ("Shounen Ai", "shounen-ai"),
        ("Slice of Life", "slice-of-life"),
        ("Spor", "spor"),
        ("Suç", "suc"),
        ("Süper Kahraman", "super-kahraman"),
        ("Tarih", "tarih"),
        ("Trajedi", "trajedi"),
        ("Vampir", "vampir"),
        ("Yaoi", "yaoi"),
        ("Yetişkin", "yetiskin"),
        ("Yuri", "yuri"),
        ("Zaman Yolculuğu", "zaman-yolculugu"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        ORDER.definition(),
        STATUS.definition(),
        GENRE.definition(),
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "webtoon/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/webtoon/")) {
        let path = format!(
            "webtoon/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = match mode {
        "popular" => format!("{SITE}/webtoon-listesi?sort=views&short_type=DESC&page={n}"),
        "latest" => format!("{SITE}/son-eklenenler?page={n}"),
        _ => {
            let mut url = format!("{SITE}/webtoon-listesi?page={n}");
            if !q.is_empty() {
                url.push_str(&format!("&q={}", encode(q.trim())));
            }
            if let Some(genre) = GENRE.selected(filters)?.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&genre={}", encode(genre)));
            }
            match STATUS.selected(filters)?.unwrap_or("") {
                "uptodate" => url.push_str("&uptodate=1"),
                "" => {}
                value => url.push_str(&format!("&status={value}")),
            }
            let sort = SORT.selected(filters)?.unwrap_or("views");
            let order = ORDER.selected(filters)?.unwrap_or("DESC");
            format!("{url}&sort={sort}&short_type={order}")
        }
    };
    let doc = document(&url)?;
    let mut books = vec![];
    let cards = if mode == "latest" {
        "article:has(h3 a)"
    } else {
        "[data-more-list=wl] > a"
    };
    for card in doc.select(cards)? {
        let (path, title) = if mode == "latest" {
            let a = card.select_first("h3 a")?.ok_or(BAD)?;
            (href(&a)?, a.text())
        } else {
            (
                href(&card)?,
                field(&card, "span.line-clamp-2")?
                    .or(card.attr("title"))
                    .ok_or(BAD)?,
            )
        };
        validate(&path)?;
        let poster = card.select_first("img")?.and_then(|img| {
            ["src", "data-src"]
                .into_iter()
                .find_map(|key| cover(img.attr(key).as_deref().map(str::trim)))
        });
        books.push(book(&path, &title, poster.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a[rel=next]")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut status = None;
    for row in doc.select("*:has(> dt + dd)")? {
        let children = row.select(":scope > dt, :scope > dd")?;
        for pair in children.windows(2) {
            let label = pair[0].text();
            if label.contains("Yazar") {
                author = Some(pair[1].text());
            }
            if label.contains("Durum") {
                status = Some(pair[1].text());
            }
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1#wt-title")?.ok_or(BAD)?,
        author,
        status,
        genres: doc
            .select("a.badge[href^='/tur/']")?
            .iter()
            .map(|a| a.text())
            .collect(),
        description: field(&doc, "#wtiDesc")?,
        cover_url: cover(attr(&doc, "meta[property='og:image']", "content")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    if n != 1 {
        return Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        }
        .into());
    }
    let prefix = format!("{}/", path.trim_end_matches('/'));
    let mut publication = Publication::default();
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for row in doc.select("#chapters > li.wt-ch")? {
        let number = row.attr("data-chapter").ok_or(BAD)?;
        let mut title = format!("Bölüm {number}");
        if let Some(name) = field(&row, ".wt-ch-n")? {
            title.push_str(&format!(" - {name}"));
        }
        let link = row.select_first("a")?.ok_or(BAD)?;
        let id = href(&link)?;
        if id.strip_prefix(&prefix).is_none_or(str::is_empty) {
            continue;
        }
        let item = chapter(path, &id, &title, number.parse().ok())?;
        let translators = row
            .select(".wt-ch-m a.fs-chip")?
            .iter()
            .map(|a| a.text().trim().to_owned())
            .filter(|label| !label.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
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
    let doc = document(&format!("{SITE}/{id}"))?;
    if doc.text().contains("Üyelere Özel") {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for img in doc.select("#images img.reader-img")? {
        let src = img
            .attr("data-src")
            .filter(|v| !v.trim().is_empty())
            .or_else(|| img.attr("src"))
            .ok_or(BAD)?;
        urls.push(image(SITE, src.trim())?);
    }
    Ok(Images::Direct(urls))
}
