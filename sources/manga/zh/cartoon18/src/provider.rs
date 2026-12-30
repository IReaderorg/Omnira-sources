use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

#[derive(Default)]
pub struct Preferences;
impl Profile for Preferences {
    fn fields() -> Vec<Field> {
        vec![Field {
            key: "ZH_HANT".into(),
            label: "Use Traditional Chinese".into(),
            kind: "switch".into(),
            defaults: vec!["false".into()],
            ..Field::default()
        }]
    }

    fn language(path: &str) -> &'static str {
        // A change to the browse preference must not relabel saved work.
        if path.starts_with("zh-hans/") {
            "zh-Hans"
        } else {
            "zh-Hant"
        }
    }
}

const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "语言",
    options: &[("简体中文", "zh-hans"), ("繁體中文", "traditional")],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Recommended", "score"),
        ("Latest", "created"),
        ("Popular", "hits"),
        ("Best", "likes"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        LANGUAGE.definition(),
        SORT.definition(),
        FilterDef::Text {
            id: "keyword".into(),
            label: "Keyword".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path.strip_prefix("zh-hans/").unwrap_or(path), "v/")
}

fn keyword(base: &str, label: &str) -> ResultOf<String> {
    let doc = document(&format!("{base}/category"))?;
    for btn in doc.select("div.content a.btn")? {
        if btn.text().trim() == label {
            let path = href(&btn)?;
            let raw = path.rsplit('/').next().ok_or(BAD)?;
            return Ok(if raw.contains('%') {
                raw.to_owned()
            } else {
                encode(raw)
            });
        }
    }
    Err(UNSUPPORTED.into())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    for prefix in [SITE, "https://cartoon18.com"] {
        if let Some(raw) = q.strip_prefix(&format!("{prefix}/")) {
            let path = local_path(raw)?;
            validate(&path)?;
            return Ok(one_book(details(&path)?));
        }
    }
    let traditional = match LANGUAGE.selected(filters)? {
        Some(choice) => choice == "traditional",
        None => settings::get("ZH_HANT").as_deref() == Some("true"),
    };
    let base = if traditional {
        SITE.to_string()
    } else {
        format!("{SITE}/zh-hans")
    };
    // A root query still needs an absolute path for the SDK origin check.
    let root = if traditional {
        format!("{SITE}/")
    } else {
        base.clone()
    };
    let url = if mode == "search" {
        let mut params = String::new();
        if !q.is_empty() {
            params.push_str(&format!("q={}&", encode(q)));
        }
        let sort = SORT.selected(filters)?.unwrap_or("score");
        params.push_str(&format!("page={n}&sort={sort}"));
        let label = filter_text(filters, "keyword");
        if q.is_empty() && !label.is_empty() {
            params.push_str(&format!("&q={}", keyword(&base, label)?));
        }
        format!("{root}?{params}")
    } else {
        let sort = if mode == "popular" { "hits" } else { "created" };
        format!("{root}?sort={sort}&page={n}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("#videos div.card")? {
        let Some(a) = card
            .select_first(".lines-2 a")?
            .or(card.select_first("a.visited")?)
        else {
            continue;
        };
        if a.text().trim().is_empty() {
            continue;
        }
        let id = href(&a)?;
        validate(&id)?;
        let img = attr(&card, "img", "data-src")?.or(attr(&card, "img", "src")?);
        books.push(book(&id, &a.text(), img.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select_first("nav .pagination .next:not(.disabled)")?
            .is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let root = "div.content h1.title ~ div.row";
    let value = |icon: &str| -> ResultOf<Option<String>> {
        Ok(doc
            .select(&format!("{root} div.my-2:has(i.{icon}) span"))?
            .get(1)
            .map(Node::text))
    };
    let selector = format!("{root} a img");
    let src = attr(&doc, &selector, "src")?.or(attr(&doc, &selector, "data-src")?);
    Ok(BookDetails {
        key,
        title: field(&doc, "div.content h1.title")?.ok_or(BAD)?,
        author: value("fa-user")?,
        description: value("fa-list")?,
        status: None,
        genres: doc
            .select(&format!("{root} div.my-2:has(i.fa-tag) span a"))?
            .iter()
            .map(Node::text)
            .collect(),
        cover_url: cover(src.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for a in doc
            .select("div.content h1.title + div a")?
            .into_iter()
            .rev()
        {
            if !a.text().trim().is_empty() {
                chapters.push(chapter(path, &href(&a)?, &a.text(), None)?);
            }
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "div#app img", &["src", "data-src"], false)
}
