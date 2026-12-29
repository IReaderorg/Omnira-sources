//! Apache-2.0, Keiyoushi extensions-source@79b9d048914d, src/es/{mangashiina,
//! megabanana,minuscreators,shadowmanga,zonatmoto}. Public navigation only.
use super::*;

pub fn mukai(segment: &str) -> ResultOf<String> {
    if let Ok(id) = decimal(segment) {
        return Ok(id.into());
    }
    let wp = format!("{SITE}/wp-json/wp/v2");
    let categories = load(&format!(
        "{wp}/categories?slug={}&_fields=id",
        clean(segment)?
    ))?;
    let categories = array(&categories)?;
    if categories.len() != 1 {
        return Err(BAD.into());
    }
    let category = &categories[0];
    let category = scalar(&category["id"])?;
    let posts = load(&format!(
        "{wp}/posts?categories={}&per_page=1&_fields=ero_seri",
        decimal(&category)?
    ))?;
    let id = scalar(&array(&posts)?.first().ok_or(BAD)?["ero_seri"])?;
    Ok(decimal(&id)?.into())
}

pub fn banana_post(segment: &str, tail: &str) -> ResultOf<BookDetails> {
    let part = if segment == "index.php" {
        format!("include={}", decimal(query_arg(tail, "p").ok_or(BAD)?)?)
    } else {
        format!("slug={}", clean(segment)?)
    };
    let rows = load(&format!(
        "{SITE}/wp-json/wp/v2/posts?{part}&_embed=wp:featuredmedia,wp:term&_fields=id,title,content,_links,_embedded"
    ))?;
    let posts = array(&rows)?;
    if posts.len() != 1 {
        return Err(BAD.into());
    }
    let id = scalar(&posts[0]["id"])?;
    banana_details(decimal(&id)?, &posts[0])
}

pub fn banana_details(path: &str, row: &Value) -> ResultOf<BookDetails> {
    if scalar(&row["id"])? != path {
        return Err(BAD.into());
    }
    let reader = load(&endpoint(CONFIG.index[0], path, "", 1, ""))?;
    let last = array(&reader["chapters"])?.last().ok_or("source.removed")?;
    let done = required(&last["title"])?.to_lowercase().contains("(fin)");
    let title = Node::parse(required(&row["title"]["rendered"])?)?.text();
    let doc = public(Node::parse(required(&row["content"]["rendered"])?)?)?;
    let text = doc
        .select("p, .wp-block-embed blockquote")?
        .into_iter()
        .map(|node| node.text())
        .filter(|v| !v.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut genres = Vec::new();
    for group in row["_embedded"]["wp:term"].as_array().into_iter().flatten() {
        for term in list(group, "name") {
            let label = Node::parse(&term)?.text();
            if !genres.contains(&label) {
                genres.push(label);
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: None,
        cover_url: art(row, CONFIG.details[3]),
        genres,
        status: done.then(|| "Completed".into()),
        description: (!text.is_empty()).then_some(text),
    })
}

// A guest is recreated per call. Replay a bounded prefix to avoid remembering
// mutable page numbers across searches with different category filters.
pub fn banana_list(q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let requested = filter_text(filters, "category").trim();
    let mut base = format!("{SITE}/wp-json/megabanana/v1/catalog?per_page=48");
    if !requested.is_empty() {
        let nav = load(&format!("{SITE}/wp-json/megabanana/v1/navigation"))?;
        let mut choices = array(&nav["items"])?.iter().filter(|row| {
            ["slug", "name"].iter().any(|&key| {
                row[key]
                    .as_str()
                    .is_some_and(|v| fold_latin(v) == fold_latin(requested))
            })
        });
        let category = choices.next().ok_or(BAD)?;
        if choices.next().is_some() {
            return Err(BAD.into());
        }
        parameter(&mut base, "category", required(&category["slug"])?);
    }
    if !q.trim().is_empty() {
        parameter(&mut base, "search", q.trim());
    }
    let mut current = 0;
    for physical in 1..=12 {
        let data = load(&format!("{base}&page={physical}"))?;
        let more = number(&data, "pages").ok_or(BAD)? > physical;
        let mut books = vec![];
        for row in array(&data["items"])?
            .iter()
            .filter(|row| row["readerReady"] == true)
        {
            let id = scalar(&row["id"])?;
            books.push(book(
                decimal(&id)?,
                required(&row["title"])?,
                art(row, "thumbnail").as_deref(),
            )?);
        }
        if !books.is_empty() {
            current += 1;
        }
        if current == n {
            return Ok(BookPage {
                books,
                has_next_page: more,
            });
        }
        if !more {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
    }
    Err(LIMIT.into())
}

pub fn minus_link(tail: &str, parts: &[&str], n: u32) -> ResultOf<BookPage> {
    let mut url = format!("{SITE}/api/buscar.php?limite=50&pagina={n}&idiomaInterfaz=ES");
    match parts {
        ["perfil", id, ..] => {
            parameter(&mut url, "orden", "recientes");
            parameter(&mut url, "autor", decimal(id)?);
        }
        ["categorias", ..] => {
            parameter(
                &mut url,
                "orden",
                query_arg(tail, "orden").unwrap_or("recientes"),
            );
            if let Some(term) = tail
                .split_once('?')
                .into_iter()
                .flat_map(|p| p.1.split('&'))
                .find_map(|v| v.strip_prefix("buscar="))
                .filter(|s| !s.is_empty())
            {
                parameter(&mut url, "buscar", &link_text(&term.replace('+', " "))?);
            }
            if let Some(kind) = query_arg(tail, "tipo") {
                parameter(&mut url, "tipo", kind);
            }
            let genre = query_arg(tail, "categoria").or_else(|| query_arg(tail, "genero"));
            if let Some(value) = genre.filter(|v| *v != "nsfw") {
                parameter(&mut url, "genero", value);
            }
            let adult =
                query_arg(tail, "nsfw").or_else(|| (genre == Some("nsfw")).then_some("solo-nsfw"));
            if let Some(value) = adult {
                if !crate::MATURE || !matches!(value, "solo-nsfw" | "todos" | "sin-nsfw") {
                    return Err(DENIED.into());
                }
                parameter(&mut url, "nsfw", value);
            }
        }
        _ => return Err(DENIED.into()),
    }
    let data = load(&url)?;
    let mut books = vec![];
    for row in array(&data["obras"])? {
        if !matches!(row["tipoEntrega"].as_str(), Some("manga" | "comic")) {
            continue;
        }
        let id = scalar(&row["id"])?;
        books.push(book(
            decimal(&id)?,
            required(&row["titulo"])?,
            art(row, "portada").as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more(&data, n, "minus"),
    })
}

pub fn shadow(path: &str) -> ResultOf<Value> {
    if !crate::MATURE {
        return Err(DENIED.into());
    }
    let id = decimal(path.strip_prefix("ext/").ok_or(DENIED)?)?;
    let data = load(&endpoint(CONFIG.details[0], path, "", 1, ""))?;
    if scalar(&data["smId"])? != id {
        return Err(BAD.into());
    }
    Ok(data)
}

pub fn shadow_index(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let series = shadow(path)?;
    let id = if series.get("capituloId").is_none() {
        "1".to_string()
    } else {
        scalar(&series["capituloId"])?
    };
    let item = chapter(path, decimal(&id)?, "Capítulo 1", Some(1.0))?;
    Ok(ChapterPage {
        chapters: vec![item],
        has_next_page: false,
    })
}

pub fn zona_index(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let mut ids = std::collections::BTreeMap::new();
    let mut slugs = BTreeSet::new();
    let mut chapters = vec![];
    let mut dates = vec![];
    let mut pages = 1;
    for page_no in 1..=12 {
        let response = load(&endpoint(CONFIG.index[0], path, "", page_no, ""))?;
        let data = &response["data"];
        if page_no == 1 {
            pages = number(data, "pagination/total_pages").unwrap_or(1);
            if pages > 12 {
                return Err(LIMIT.into());
            }
        }
        for row in array(&data["items"])? {
            let id = scalar(&row["id"])?;
            decimal(&id)?;
            let slug = clean(required(&row["slug"])?)?;
            if let Some(old) = ids.insert(id, slug.to_owned()) {
                if old != slug {
                    return Err(BAD.into());
                }
                continue;
            }
            if !slugs.insert(slug.to_owned()) {
                return Err(BAD.into());
            }
            if slugs.len() > 4096 {
                return Err(LIMIT.into());
            }
            let label = scalar(&row["chapter_number"])?;
            let title = value(row, "title")
                .map(|v| format!("#{label} - {v}"))
                .unwrap_or_else(|| format!("#{label}"));
            chapters.push(chapter(path, slug, &title, label.parse().ok())?);
            dates.push(value(row, "release_date").unwrap_or_default());
        }
        if u64::from(page_no) >= pages {
            break;
        }
    }
    times(&mut chapters, &dates, None)?;
    chapters.sort_by(|a, b| {
        a.number
            .partial_cmp(&b.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

const ZONA_GENRES: &[(&str, &str)] = &[
    ("2", "Acción"),
    ("6198", "Animación"),
    ("861", "Apocalíptico"),
    ("26", "Artes Marciales"),
    ("3", "Aventura"),
    ("103", "Boys Love"),
    ("356", "Ciberpunk"),
    ("21", "Ciencia Ficción"),
    ("4", "Comedia"),
    ("41", "Crimen"),
    ("88", "Demonios"),
    ("37", "Deporte"),
    ("15", "Drama"),
    ("32", "Ecchi"),
    ("1168", "Extranjero"),
    ("1027", "Familia"),
    ("5", "Fantasia"),
    ("22", "Girls Love"),
    ("181", "Gore"),
    ("1109", "Guerra"),
    ("183", "Género Bender"),
    ("8", "Harem"),
    ("81", "Historia"),
    ("82", "Horror"),
    ("6", "Magia"),
    ("144", "Mecha"),
    ("342", "Militar"),
    ("40", "Misterio"),
    ("403", "Musica"),
    ("219", "Niños"),
    ("141", "Oeste"),
    ("820", "Parodia"),
    ("111", "Policiaco"),
    ("36", "Psicológico"),
    ("147", "Realidad"),
    ("27", "Realidad Virtual"),
    ("33", "Recuentos de la vida"),
    ("60", "Reencarnación"),
    ("16", "Romance"),
    ("99", "Samurái"),
    ("7", "Sobrenatural"),
    ("116", "Superpoderes"),
    ("112", "Supervivencia"),
    ("470", "Telenovela"),
    ("49", "Thriller"),
    ("46", "Tragedia"),
    ("1464", "Traps"),
    ("345", "Vampiros"),
    ("23", "Vida Escolar"),
];
const ZONA_STATUS: &[(&str, &str)] = &[
    ("12", "Publicándose"),
    ("19", "Finalizado"),
    ("174", "Pausado"),
    ("198", "Cancelado"),
];
const ZONA_TYPES: &[(&str, &str)] = &[
    ("207", "Doujinshi"),
    ("14", "Manga"),
    ("31", "Manhua"),
    ("87", "Manhwa"),
    ("214", "Novela"),
    ("976", "OEL"),
    ("12312", "One shot"),
];

pub fn zona_option(field: &str, input: &str) -> ResultOf<&'static str> {
    let options = match field {
        "status[]" => ZONA_STATUS,
        "type[]" => ZONA_TYPES,
        "genres[]" => ZONA_GENRES,
        _ => return Err(BAD.into()),
    };
    let key = fold_latin(input);
    options
        .iter()
        .find_map(|&(id, name)| (id == input || fold_latin(name) == key).then_some(id))
        .ok_or_else(|| BAD.into())
}

pub fn zona_genres(data: &Value) -> Vec<String> {
    data["genres"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = scalar(item).ok()?;
            ZONA_GENRES
                .iter()
                .find_map(|&(key, name)| (key == id).then(|| name.into()))
        })
        .collect()
}

pub fn zona_status(data: &Value) -> Option<String> {
    let states = data["status"].as_array()?;
    [
        (12, "Ongoing"),
        (19, "Completed"),
        (174, "On hiatus"),
        (198, "Cancelled"),
    ]
    .into_iter()
    .find_map(|(id, label)| {
        states
            .iter()
            .any(|v| v.as_u64() == Some(id))
            .then(|| label.into())
    })
}

pub fn minus_genres(data: &Value) -> Vec<String> {
    let mut names = match data["tipoEntrega"].as_str() {
        Some("comic") => vec!["Cómic".to_string()],
        Some("manga") => vec!["Manga".to_string()],
        _ => vec![],
    };
    for term in data["genero"]
        .as_str()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        let options = [
            "Acción",
            "Aventura",
            "Comedia",
            "Drama",
            "Fantasía",
            "Romance",
            "Terror",
            "Ciencia ficción",
            "Misterio",
            "Suspenso",
            "Sobrenatural",
            "Psicológico",
            "Slice of life",
            "Vida escolar",
            "Deportes",
            "Artes marciales",
            "Mecha",
            "Isekai",
            "Histórico",
            "Música",
            "Cocina",
            "Magia",
            "Superhéroes",
            "Crimen",
            "Post-apocalíptico",
            "Cyberpunk",
            "Steampunk",
            "Guerra",
            "Parodia",
            "Tragedia",
            "Reconfortante",
            "Novela gráfica",
            "Informativo",
            "Biográfico",
            "Animales",
            "Supervivencia",
            "Reencarnación",
            "Mitología",
            "Shonen",
            "Shojo",
            "Seinen",
            "Josei",
            "Kodomo",
            "Boys Love",
            "Girls Love",
            "NSFW",
        ];
        let name = options
            .into_iter()
            .find(|label| latin_slug(label) == term)
            .unwrap_or(term);
        if names.len() >= 96 {
            break;
        }
        names.push(name.to_owned());
    }
    names
}
