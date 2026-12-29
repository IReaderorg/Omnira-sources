//! Apache-2.0. Adapted from Keiyoushi src/es/leermangaesp at 79b9d048914d.
use super::*;

const TYPE: Menu = Menu {
    id: "tipo",
    label: "Tipo",
    items: &[
        ("Todos", ""),
        ("Manga", "Manga"),
        ("Manhwa", "Manhwa"),
        ("Manhua", "Manhua"),
    ],
};
const COUNT: Menu = Menu {
    id: "capitulos",
    label: "Capítulos",
    items: &[
        ("Todos", ""),
        ("10+ caps", "10"),
        ("30+ caps", "30"),
        ("50+ caps", "50"),
        ("100+ caps", "100"),
    ],
};

pub(super) fn filters() -> Vec<FilterDef> {
    vec![
        TYPE.definition(),
        COUNT.definition(),
        FilterDef::Text {
            id: "generos".into(),
            label: "Géneros (nombres separados por comas)".into(),
        },
    ]
}

pub(super) fn work(path: &str) -> ResultOf<&str> {
    clean(
        path.strip_prefix("info/")
            .ok_or(DENIED)?
            .trim_end_matches('/'),
    )
}

pub(super) fn link(input: &str) -> ResultOf<BookPage> {
    let tail = public_link(input, &[])?.split('?').next().ok_or(BAD)?;
    let mut parts = tail.split('/');
    if !matches!(parts.next(), Some("info" | "lectura")) {
        return Err(DENIED.into());
    }
    let slug = clean(parts.next().ok_or(DENIED)?)?;
    Ok(one_book(details(&format!("info/{slug}/"))?))
}

pub(super) fn search(url: &mut String, f: &[FilterValue]) -> ResultOf<()> {
    let kind = TYPE.selected(f)?;
    if !kind.is_empty() {
        parameter(url, "tipo", kind);
    }
    let selected = filter_text(f, "generos");
    if !selected.is_empty() {
        let doc = page(&format!("{SITE}/biblioteca/"))?;
        let mut roster = Vec::new();
        for node in doc.select("button[data-genero]")? {
            if let Some(name) = select(&node, "@data-genero")? {
                roster.push(name);
            }
        }
        let mut tags = Vec::new();
        for raw in selected.split(',').map(str::trim).filter(|v| !v.is_empty()) {
            let normalized = fold_latin(raw);
            let name = roster
                .iter()
                .find(|v| v.as_str() == raw)
                .or_else(|| {
                    let mut matches = roster.iter().filter(|v| fold_latin(v) == normalized);
                    let first = matches.next()?;
                    matches.next().is_none().then_some(first)
                })
                .ok_or(BAD)?;
            if !tags.contains(name) {
                tags.push(name.clone());
            }
        }
        if !tags.is_empty() {
            parameter(url, "generos", &tags.join(","));
        }
    }
    let count = COUNT.selected(f)?;
    if !count.is_empty() {
        parameter(url, "capitulos", count);
    }
    Ok(())
}

pub(super) fn describe(doc: &Node, info: &mut BookDetails) -> ResultOf<()> {
    let mut labels = Vec::new();
    for key in ["data-manga-tipo", "data-manga-demografia"] {
        if let Some(value) = attr(doc, "body", key)?
            && !value.trim().is_empty()
        {
            labels.push(value.trim().to_owned());
        }
    }
    labels.append(&mut info.genres);
    let mut seen = BTreeSet::new();
    labels.retain(|v| seen.insert(v.to_lowercase()));
    info.genres = labels;
    let status = info.status.as_deref().map(fold_latin).unwrap_or_default();
    info.status = if status.contains("en curso") {
        Some("Ongoing".into())
    } else if status.contains("finalizado") || status.contains("completo") {
        Some("Completed".into())
    } else {
        None
    };
    let alternatives = terms(doc, ".alternate-titles li")?.join(", ");
    detail_line(&mut info.description, "Títulos alternativos", &alternatives);
    spanish_rating(info, field(doc, "#rating-avg")?, false);
    Ok(())
}

pub(super) fn index(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let slug = work(path)?;
    let mut url = format!("{SITE}/{path}");
    let mut visited = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut chapters = vec![];
    let mut dates = vec![];
    // Follow each published continuation once. Read the whole index before
    // reversing so older chapters on later pages remain before newer ones.
    for _ in 0..12 {
        if !visited.insert(url.clone()) {
            return Err(BAD.into());
        }
        let doc = page(&url)?;
        for a in doc.select(CONFIG.chapters[0])? {
            if !shown(&a)? {
                continue;
            }
            let id = route(&url, &need(&a, "@href")?)?;
            if !id.starts_with(&format!("lectura/{slug}/")) {
                return Err(DENIED.into());
            }
            if !seen.insert(id.clone()) {
                continue;
            }
            let num = select(&a, "@data-chapter")?.and_then(|v| v.parse().ok());
            chapters.push(chapter(path, &id, &need(&a, CONFIG.chapters[2])?, num)?);
            dates.push(field(&a, CONFIG.chapters[3])?.unwrap_or_default());
            if chapters.len() > 4096 {
                return Err(LIMIT.into());
            }
        }
        let Some(raw) = select(&doc, "#more-link@href")? else {
            times(&mut chapters, &dates, None)?;
            chapters.reverse();
            return Ok(ChapterPage {
                chapters,
                has_next_page: false,
            });
        };
        let next = at(&url, &raw)?;
        let tail = public_link(&next, &[])?;
        if tail.starts_with("info/")
            && tail.split('/').nth(1).and_then(|v| v.split('?').next()) != Some(slug)
        {
            return Err(DENIED.into());
        }
        url = next;
    }
    Err(LIMIT.into())
}
