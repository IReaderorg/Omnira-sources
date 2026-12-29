//! Apache-2.0. Adapted from Keiyoushi src/pt/fenixproject @79b9d048914d.
use super::*;
use std::collections::BTreeMap;

const GENRES: &[(&str, &str)] = &[
    ("Todos", ""),
    ("Adaptação", "12"),
    ("Amigos de Infância", "14"),
    ("Angústia", "15"),
    ("Animais", "51"),
    ("Aventura", "2"),
    ("Ação", "1"),
    ("Casamento Arranjado", "17"),
    ("Comédia", "3"),
    ("Conto", "18"),
    ("Dark Romance", "9"),
    ("Demônios", "50"),
    ("Drama", "4"),
    ("Escolar", "19"),
    ("Escritório", "20"),
    ("Familia", "48"),
    ("Fantasia", "5"),
    ("Ficção Científica", "49"),
    ("Harém Reverso", "24"),
    ("Histórico", "11"),
    ("Josei", "25"),
    ("Magia", "26"),
    ("Mistério", "6"),
    ("Moderno", "10"),
    ("Médico", "38"),
    ("Oneshot", "29"),
    ("Redenção", "30"),
    ("Reencarnação", "31"),
    ("Romance", "7"),
    ("Shoujo", "33"),
    ("Shounen", "34"),
    ("Slice of Life", "35"),
    ("Sobrenatural", "36"),
    ("Stalker", "37"),
    ("Terror", "8"),
    ("Tragédia", "39"),
    ("Traição", "40"),
    ("Transmigração", "41"),
    ("Troca de Corpos", "42"),
    ("Vampiro", "43"),
    ("Viagem no Tempo", "44"),
    ("Vingança", "47"),
    ("Yuri", "46"),
];

pub(super) fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Select {
        id: "genero".into(),
        label: "Gênero".into(),
        options: GENRES.iter().map(|v| v.0.to_string()).collect(),
    }]
}

pub(super) fn listing(f: &[FilterValue], n: u32) -> ResultOf<String> {
    let genre = filter_text(f, "genero");
    let id = GENRES
        .iter()
        .find(|(label, id)| genre == *label || genre == *id)
        .ok_or(BAD)?
        .1;
    Ok(if id.is_empty() {
        format!("{SITE}/manhwas?pagina={n}")
    } else {
        format!("{SITE}/manhwas?genero={id}&pagina={n}")
    })
}

pub(super) fn describe(doc: &Node, info: &mut BookDetails) -> ResultOf<()> {
    let mut credits = Vec::new();
    for (label, value) in doc.select("dl dt")?.iter().zip(doc.select("dl dt + *")?) {
        let name = value.text();
        let name = name.trim();
        if name.is_empty() || name == "—" {
            continue;
        }
        match label.text().trim() {
            "Autor" | "Artista" => {
                if !credits.iter().any(|v| v == name) {
                    credits.push(name.to_owned());
                }
            }
            "Status" => {
                let state = name.to_lowercase();
                info.status = [
                    ("andamento", "Ongoing"),
                    ("conclu", "Completed"),
                    ("hiato", "Hiatus"),
                    ("cancel", "Cancelled"),
                ]
                .iter()
                .find_map(|(needle, label)| state.contains(*needle).then(|| label.to_string()));
            }
            _ => {}
        }
    }
    if !credits.is_empty() {
        info.author = Some(credits.join(", "));
    }
    for (heading, content) in doc.select("h2")?.iter().zip(doc.select("h2 + *")?) {
        if heading.text().trim() == "Sinopse" {
            info.description = Some(content.text().trim().to_owned()).filter(|s| !s.is_empty());
            break;
        }
    }
    Ok(())
}

fn number(id: &str) -> Option<f32> {
    let tail = id.split_once("capitulo-")?.1;
    let n = tail
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?;
    n.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn date(text: &str) -> Option<String> {
    let fields: Vec<_> = text.trim().split('/').collect();
    let [day, month, year] = fields.as_slice() else {
        return None;
    };
    if year.len() != 4
        || month.len() != 2
        || day.len() != 2
        || !fields.iter().all(|s| s.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    // Sao Paulo stopped changing clocks in 2019.
    if *year < "2020" {
        return Some(format!("{year}-{month}-{day}"));
    }
    Some(format!("{year}-{month}-{day}T00:00:00-03:00"))
}

fn entry(path: &str, id: &str, label: Option<String>) -> ResultOf<ChapterItem> {
    let n = number(id);
    let title = label
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| match n {
            Some(value) => format!("Capítulo {value}"),
            None => "Capítulo".to_owned(),
        });
    chapter(path, id, &title, n)
}

pub(super) fn index(path: &str, doc: &Node, url: &str) -> ResultOf<ChapterPage> {
    let cards = doc.select(CONFIG.chapters[0])?;
    let mut short = Vec::new();
    let mut dates = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut locked = BTreeSet::new();
    for card in &cards {
        let Some(raw) = select(card, CONFIG.chapters[1])? else {
            continue;
        };
        let id = reference(url, &raw)?;
        if !shown(card)? {
            locked.insert(id);
            continue;
        }
        if !seen.insert(id.clone()) {
            continue;
        }
        let item = entry(path, &id, field(card, CONFIG.chapters[2])?)?;
        if let Some(date) = card.select("span")?.iter().find_map(|s| date(&s.text())) {
            dates.insert(item.key.clone(), date);
        }
        short.push((id, item));
    }
    let mut chapters = Vec::new();
    if cards.len() >= 10
        && let Some((latest, _)) = short.first()
    {
        let latest = format!("{SITE}/{latest}");
        let chapter_doc = page(&latest)?;
        seen.clear();
        for a in chapter_doc.select("#chapter-select-top a[href*='/capitulo-']")? {
            if !shown(&a)? {
                continue;
            }
            let id = reference(&latest, &need(&a, "@href")?)?;
            if locked.contains(&id) || !seen.insert(id.clone()) {
                continue;
            }
            chapters.push(entry(path, &id, Some(a.text()))?);
        }
    }
    if chapters.is_empty() {
        chapters.extend(
            short
                .into_iter()
                .filter(|(id, _)| !locked.contains(id))
                .map(|(_, item)| item),
        );
    }
    chapters.sort_by(|a, b| {
        a.number
            .partial_cmp(&b.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let dates: Vec<_> = chapters
        .iter()
        .map(|row| dates.remove(&row.key).unwrap_or_default())
        .collect();
    times(&mut chapters, &dates, None)?;
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
