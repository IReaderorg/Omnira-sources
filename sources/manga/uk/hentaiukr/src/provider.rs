use crate::{SITE, reader::*};
use omnira_source_sdk::templates::catalog::Select;

const FIRST: Select<'static> = Select {
    id: "first",
    label: "Тільки перші розділи",
    options: &[("Ні", ""), ("Так", "1")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        FIRST.definition(),
        FilterDef::Text {
            id: "include".into(),
            label: "Теґи".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Без теґів".into(),
        },
        FilterDef::Text {
            id: "types".into(),
            label: "Категорії".into(),
        },
        FilterDef::Text {
            id: "without".into(),
            label: "Без категорій".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (group, _) = path.split_once('/').ok_or(DENIED)?;
    if !matches!(group, "manga" | "maliopys" | "korean") {
        return Err(DENIED.into());
    }
    work_path(path, &format!("{group}/"))
}

fn number(title: &str) -> f32 {
    title
        .split(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | ','))
        .rev()
        .find_map(|s| {
            s.trim_matches(['.', ','])
                .replace(',', ".")
                .parse::<f32>()
                .ok()
        })
        .filter(|v| v.is_finite())
        .unwrap_or(1.0)
}

fn series_name(title: &str) -> &str {
    let value = title.trim_end_matches([')', ']']);
    let rest = value.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ','));
    if value == rest || rest.trim().is_empty() {
        return title;
    }
    let rest = rest.trim_end_matches([' ', '(', '[', '–', '—', '-']);
    let stem = rest
        .rsplit_once(' ')
        .and_then(|(s, word)| {
            matches!(
                word.to_lowercase().as_str(),
                "розділ"
                    | "роз."
                    | "додаток"
                    | "номер"
                    | "епізод"
                    | "глава"
                    | "день"
                    | "том"
                    | "частина"
                    | "ч."
            )
            .then_some(s)
        })
        .unwrap_or(rest);
    stem.trim_end_matches([' ', ':', ',', '.', '-', '–', '—'])
}

fn terms<'a>(filters: &'a [FilterValue], id: &str) -> Vec<&'a str> {
    filter_text(filters, id)
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if n > 1 {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let path = local_path(raw)?;
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let data = xhr_json(&format!("{SITE}/search/objects.json"))?;
    let needle = q.to_lowercase();
    let first = FIRST.selected(filters)? == Some("1");
    let include = terms(filters, "include");
    let exclude = terms(filters, "exclude");
    let types = terms(filters, "types");
    let without = terms(filters, "without");
    let mut rows = vec![];
    for (key, label) in [
        ("manga", "Манґа"),
        ("maliopys", "Мальопис"),
        ("korean", "Веб"),
    ] {
        if (!types.is_empty() && !types.contains(&key) && !types.contains(&label))
            || without.contains(&key)
            || without.contains(&label)
        {
            continue;
        }
        for item in array(&data[key])? {
            let title = required(&item["name"])?.replace(" [Р18+]", "");
            let en = item["eng_name"].as_str().unwrap_or_default();
            if !title.to_lowercase().contains(&needle) && !en.to_lowercase().contains(&needle)
                || first && number(&title) > 1.0
            {
                continue;
            }
            let tags = array(&item["tags"])?;
            let has = |tag: &&str| tags.iter().any(|t| t["name"] == *tag);
            if !include.iter().all(has) || exclude.iter().any(has) {
                continue;
            }
            let path = local_path(required(&item["url"])?)?;
            validate(&path)?;
            rows.push((
                required(&item["add_date"])?,
                book(&path, &title, item["thumb"].as_str())?,
            ));
        }
    }
    rows.sort_by(|a, b| b.0.cmp(a.0));
    Ok(BookPage {
        books: rows.into_iter().map(|(_, row)| row).collect(),
        has_next_page: false,
    })
}

fn name(doc: &Node) -> ResultOf<String> {
    Ok(field(doc, ".info .names #name-ukr")?
        .ok_or(BAD)?
        .replace(" [Р18+]", ""))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut lines = vec![];
    for selector in [
        ".info #about",
        ".info .names #names-other",
        ".info #year",
        ".info #sourse",
    ] {
        lines.extend(field(&doc, selector)?);
    }
    Ok(BookDetails {
        key,
        title: series_name(&name(&doc)?).into(),
        author: field(&doc, ".info #author")?,
        genres: doc
            .select(".tags a .name")?
            .iter()
            .map(Node::text)
            .collect(),
        status: None,
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        cover_url: cover(attr(&doc, ".cover img#img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let current = name(&doc)?;
        let index = number(&current);
        chapters.push(chapter(
            path,
            path,
            &format!("Розділ {index}"),
            Some(index),
        )?);
        for a in doc.select(".chapters .list a")? {
            let id = href(&a)?;
            if id == path {
                continue;
            }
            validate(&id)?;
            let title = field(&a, ".name")?.ok_or(BAD)?.replace(" [Р18+]", "");
            let index = number(&title);
            let mut label = format!("Розділ {index}");
            if index == 1.0 && series_name(&title) != series_name(&current) {
                label.push_str(&format!(" {}", series_name(&title)));
            }
            chapters.push(chapter(path, &id, &label, Some(index))?);
        }
        chapters.sort_by(|a, b| {
            b.number
                .unwrap_or_default()
                .total_cmp(&a.number.unwrap_or_default())
        });
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        &format!("{}vertical_reader.html", id),
        ".reader .page img",
        &["src"],
        false,
    )
}
