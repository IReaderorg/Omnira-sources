use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const GENRE: Select<'static> = Select {
    id: "genre",
    label: "Tür",
    options: &[
        ("Tüm Türler", ""),
        ("Adaptasyon", "adaptasyon"),
        ("Aksiyon", "aksiyon"),
        ("Baba-kız serisi", "baba-kiz-serisi"),
        ("BilimKurgu", "bilimkurgu"),
        ("Büyü", "buyu"),
        ("Çocukluk aşkı", "cocukluk-aski"),
        ("Çok yakında", "yakinda"),
        ("Doğaüstü", "dogaustu"),
        ("Dövüş sanatları", "dovus-sanatlari"),
        ("Dram", "dram"),
        ("Drama", "drama"),
        ("Fantastik", "fantastik"),
        ("Fantezi", "fantezi"),
        ("Gerilim", "gerilim"),
        ("Gizem", "gizem"),
        ("Hayatta kalma", "hayatta-kalma"),
        ("Hayattan kesitler", "hayattan-kesitler"),
        ("İsekai", "isekai"),
        ("Komedi", "komedi"),
        ("Comedy", "comedy"),
        ("Macera", "macera"),
        ("Modern", "modern"),
        ("Murim", "murim"),
        ("Okul hayatı", "okul-hayati"),
        ("Oneshot", "oneshot"),
        ("Psikolojik", "psikolojik"),
        ("Reenkarnasyon", "reenkarnasyon"),
        ("Reverse Harem", "reverse-harem"),
        ("Romantik", "romantik"),
        ("Romantizm", "romantizm"),
        ("Sahte Evlilik", "sahte-evlilik"),
        ("School Life", "school-life"),
        ("Sci-fi", "sci-fi"),
        ("Shoujo", "shoujo"),
        ("Shouju", "shouju"),
        ("Sistem", "sistem"),
        ("Slice of Life", "slice-of-life"),
        ("Tarihî", "tarihi"),
        ("Ters Harem", "ters-harem"),
        ("Trajedi", "trajedi"),
        ("Webtoon", "webtoon"),
        ("Zamanda Yolculuk", "zamanda-yolculuk"),
        ("Zindan / Kule", "zindan"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![GENRE.definition()]
}

fn poster(el: &Node, selector: &str) -> ResultOf<Option<String>> {
    let Some(img) = el.select_first(selector)? else {
        return Ok(None);
    };
    for key in ["data-srcset", "srcset"] {
        if let Some(srcset) = img
            .attr(key)
            .filter(|s| !s.trim_start().starts_with("data:"))
            && let Some(url) = srcset
                .rsplit(',')
                .find_map(|candidate| cover(candidate.split_whitespace().next()))
        {
            return Ok(Some(url));
        }
    }
    Ok(["data-src", "src"]
        .into_iter()
        .find_map(|key| cover(img.attr(key).as_deref().map(str::trim))))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!(
            "manga/{}/",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let genre = GENRE.selected(filters)?.unwrap_or("");
    let (url, cards, links, img) = if mode == "popular" {
        (
            format!("{SITE}/siralamalar/?rank_tab=views"),
            "li.ymk-rank-row",
            "h2 a",
            "a.ymk-rank-cover img",
        )
    } else {
        let mut url = if !q.is_empty() {
            format!("{SITE}/?s={}", encode(q.trim()))
        } else if !genre.is_empty() {
            format!("{SITE}/genres/{genre}/")
        } else {
            format!("{SITE}/manga/")
        };
        if n > 1 {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&format!("pg={n}"));
        }
        (
            url,
            "article.ymk-card-view",
            "a.ymk-card-title-link",
            "img.ymk-card-poster-img",
        )
    };
    let doc = document(&url)?;
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for card in doc.select(cards)? {
        let a = card.select_first(links)?.ok_or(BAD)?;
        let path = href(&a)?;
        validate(&path)?;
        if seen.insert(path.clone()) {
            books.push(book(&path, &a.text(), poster(&card, img)?.as_deref())?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page: mode != "popular" && doc.select_first("a.next.page-numbers")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let hero = doc.select_first(".ymk-series-hero-card")?.ok_or(BAD)?;
    let mut people = vec![];
    for row in doc.select("#ymkSeriesTab-info div:has(> span)")? {
        if field(&row, ":scope > span")?.is_some_and(|s| s.contains("Yazar") || s.contains("Çizer"))
            && let Some(person) = field(&row, ":scope > strong")?
        {
            people.push(person);
        }
    }
    let mut status = None;
    for row in doc.select(".ymk-qm-item")? {
        if field(&row, ".ymk-qm-label")?.is_some_and(|s| s.contains("Durum")) {
            status = field(&row, ".ymk-qm-value")?;
        }
    }
    Ok(BookDetails {
        key,
        title: field(&hero, "h1")?.ok_or(BAD)?,
        status,
        author: (!people.is_empty()).then(|| people.join(", ")),
        cover_url: poster(&hero, "img.ymk-card-poster-img")?,
        genres: doc
            .select(".ymk-series-genre-pill span")?
            .iter()
            .map(|a| a.text())
            .collect(),
        description: field(&doc, ".ymk-series-synopsis-content")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        });
    }
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for a in doc.select("#ymkSeriesChapterListContainer a.ymk-chapter-item")? {
        let mut label = field(&a, ".ymk-ch-num-label")?.ok_or(BAD)?;
        if let Some(title) = a.attr("data-ch-title").filter(|s| !s.is_empty()) {
            label.push_str(&format!(" - {title}"));
        }
        chapters.push(chapter(
            path,
            &href(&a)?,
            &label,
            a.attr("data-ch-num").and_then(|s| s.parse().ok()),
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        id,
        "#ymkReaderPages img.ymk-chapter-img",
        &["data-src", "src"],
        false,
    )
}
