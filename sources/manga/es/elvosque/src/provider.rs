use crate::{SITE, reader::*};

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "archive/")
}

fn archive() -> ResultOf<Vec<BookDetails>> {
    let doc = document(&format!("{SITE}/archive/"))?;
    let mut list = vec![];
    for card in doc.select("[id^=portadaserie]")? {
        let raw = card.attr("id").ok_or(BAD)?;
        let id = decimal(raw.strip_prefix("portadaserie").ok_or(BAD)?)?;
        let about = doc
            .select_first(&format!("#contenido_serie{id}"))?
            .ok_or(BAD)?;
        let path = href(&about.select_first("a[href*='/archive/']")?.ok_or(BAD)?)?;
        validate(&path)?;
        let description = about
            .select("p")?
            .iter()
            .map(Node::text)
            .collect::<Vec<_>>()
            .join("\n\n");
        list.push(BookDetails {
            key: format!("{SITE}/{path}"),
            title: field(&card, "p")?.ok_or(BAD)?,
            author: Some("Morán · Laurielle".into()),
            description: (!description.is_empty()).then_some(description),
            genres: vec![],
            status: None,
            cover_url: cover(attr(&card, "img", "src")?.as_deref()),
        });
    }
    Ok(list)
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n == 1 {
        let direct = q
            .strip_prefix(&format!("{SITE}/"))
            .and_then(|s| s.split_once('/'))
            .filter(|(prefix, _)| matches!(*prefix, "archive" | "comic"))
            .and_then(|(_, rest)| rest.split('/').next());
        for (index, row) in archive()?.into_iter().enumerate() {
            let found = match direct {
                Some(id) if decimal(id).is_ok() => {
                    if index >= 6 {
                        return Err(LIMIT.into());
                    }
                    let path = row.key.strip_prefix(&format!("{SITE}/")).ok_or(DENIED)?;
                    chapters(path, 1)?
                        .chapters
                        .iter()
                        .any(|ch| ch.key.contains(&format!("/{id}/")))
                }
                Some(id) => row.key == format!("{SITE}/archive/{id}/"),
                None => row.title.to_lowercase().contains(&q.to_lowercase()),
            };
            if found {
                books.push(BookItem {
                    key: row.key,
                    title: row.title,
                    author: row.author,
                    cover_url: row.cover_url,
                });
                if direct.is_some() {
                    break;
                }
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    archive()?
        .into_iter()
        .find(|row| row.key == key)
        .ok_or_else(|| DENIED.into())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for (i, a) in doc
            .select("#content_div2 p > a[href*='/comic/']")?
            .iter()
            .enumerate()
            .rev()
        {
            let id = href(a)?;
            if !id.starts_with("comic/") {
                return Err(DENIED.into());
            }
            let title = a.text();
            let date = field(a, "i")?.unwrap_or_default();
            let name = title
                .strip_suffix(&date)
                .unwrap_or(&title)
                .trim_start_matches('-')
                .trim();
            chapters.push(chapter(path, &id, name, Some((i + 1) as f32))?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".img_holder img", &["src"], false)
}
