use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const ORDER: Select<'static> = Select {
    id: "order",
    label: "Urutkan",
    options: &[
        ("Relevan", ""),
        ("Update Terbaru", "latest"),
        ("Trending", "trending"),
        ("Paling Dilihat", "views"),
        ("Rating", "rating"),
        ("Chapter Terbanyak", "chapters"),
        ("Baru Ditambahkan", "new"),
        ("A-Z", "alphabet"),
        ("Z-A", "za"),
        ("Semua", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
        ("Semua tahun", ""),
        ("Salah satu genre", ""),
        ("Semua genre", "and"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
        ("Hiatus", "hiatus"),
        ("Semua tahun", ""),
        ("Salah satu genre", ""),
        ("Semua genre", "and"),
    ],
};
const OP: Select<'static> = Select {
    id: "op",
    label: "Cocokan genre",
    options: &[("Salah satu genre", ""), ("Semua genre", "and")],
};
const TAG: Select<'static> = Select {
    id: "tag",
    label: "Project",
    options: &[("Semua", ""), ("Project", "project")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        ORDER.definition(),
        STATUS.definition(),
        OP.definition(),
        TAG.definition(),
        FilterDef::Text {
            id: "types".into(),
            label: "Tipe".into(),
        },
        FilterDef::Text {
            id: "year".into(),
            label: "Tahun rilis".into(),
        },
        FilterDef::Text {
            id: "chmin".into(),
            label: "Jumlah chapter minimal".into(),
        },
        FilterDef::Text {
            id: "chmax".into(),
            label: "Jumlah chapter maksimal".into(),
        },
        FilterDef::Text {
            id: "genres".into(),
            label: "Genre".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Tanpa genre".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "komik/")
}

fn arguments(q: &str, filters: &[FilterValue]) -> ResultOf<String> {
    let mut args = vec![];
    if !q.is_empty() {
        args.push(format!("q={}", encode(q)));
    }
    if let Some(order) = ORDER.selected(filters)?.filter(|s| !s.is_empty()) {
        args.push(format!("order={order}"));
    }
    for name in filter_text(filters, "types")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let kind = name.to_ascii_lowercase();
        if !matches!(kind.as_str(), "manga" | "manhwa" | "manhua") {
            return Err(UNSUPPORTED.into());
        }
        args.push(format!("types%5B%5D={kind}"));
    }
    for def in [STATUS, TAG] {
        if let Some(value) = def.selected(filters)?.filter(|s| !s.is_empty()) {
            args.push(format!("{}={value}", def.id));
        }
    }
    let year = filter_text(filters, "year");
    let doc = if ["year", "genres", "exclude"]
        .iter()
        .any(|id| !filter_text(filters, id).is_empty())
    {
        Some(document(&format!("{SITE}/search/"))?)
    } else {
        None
    };
    if !year.is_empty() {
        let choices = doc
            .as_ref()
            .ok_or(BAD)?
            .select("select[name='year'] option[value]")?;
        if !choices
            .iter()
            .any(|v| v.attr("value").as_deref() == Some(year))
        {
            return Err(UNSUPPORTED.into());
        }
        args.push(format!("year={}", encode(year)));
    }
    for id in ["chmin", "chmax"] {
        if let Ok(value) = filter_text(filters, id).parse::<u32>()
            && value > 0
        {
            args.push(format!("{id}={value}"));
        }
    }
    if OP.selected(filters)? == Some("and") {
        args.push("op=and".to_string());
    }
    if let Some(doc) = doc {
        let items = doc.select("#genrePick button[data-g]")?;
        for key in ["genres", "exclude"] {
            for name in filter_text(filters, key)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let button = items
                    .iter()
                    .find(|el| el.text() == name || el.attr("data-g").as_deref() == Some(name))
                    .ok_or(UNSUPPORTED)?;
                args.push(format!(
                    "{key}%5B%5D={}",
                    encode(&button.attr("data-g").ok_or(BAD)?)
                ));
            }
        }
    }
    Ok(args.join("&"))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/komik/")) {
        let path = format!("komik/{}/", raw.split(['/', '?']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut args = match mode {
        "popular" => "order=trending".to_string(),
        "latest" => "order=latest".to_string(),
        _ => arguments(q, filters)?,
    };
    if !args.is_empty() {
        args.push('&');
    }
    let data = xhr_json(&format!("{SITE}/api/browse?{args}page={n}"))?;
    let doc = Node::parse(data["html"].as_str().ok_or(BAD)?)?;
    let mut books = vec![];
    for card in doc.select("article.card")? {
        let link = card.select_first("a.card-cover")?.ok_or(BAD)?;
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&card, ".card-title")?.ok_or(BAD)?,
            attr(&link, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["page"].as_u64().ok_or(BAD)? < data["pages"].as_u64().ok_or(BAD)?,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    for row in doc.select("dl.info-table > div")? {
        if field(&row, "dt")?.as_deref() == Some("Author") {
            author = field(&row, "dd")?.filter(|s| s != "-");
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.d-title")?.ok_or(BAD)?,
        author,
        description: field(&doc, ".info-syn .syn-body")?,
        status: field(&doc, ".d-badges [class*='st-txt-']")?,
        genres: doc
            .select(".d-genres a.chip")?
            .iter()
            .map(Node::text)
            .collect(),
        cover_url: cover(attr(&doc, "#dCover", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for row in doc.select("#chList > li")? {
        let a = row.select_first("a")?.ok_or(BAD)?;
        let num = row.attr("data-n").and_then(|s| s.parse().ok());
        chapters.push(chapter(
            path,
            &href(&a)?,
            &field(&a, ".ch-name")?.ok_or(BAD)?,
            num,
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "figure.rd-page img", &["src"], false)
}
