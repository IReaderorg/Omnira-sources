use super::*;
use omnira_source_sdk::{host::html::Node, simple::encode_query_component as enc};
pub const LANG: Select<'static> = Select {
    id: "locale",
    label: "Language",
    options: &[
        ("English", "en"),
        ("Français", "fr"),
        ("Português", "pt"),
        ("Español", "es"),
        ("Bahasa Indonesia", "id"),
    ],
};
const GENRES: [&str; 15] = [
    "All",
    "Romance",
    "Action",
    "Fantasy",
    "BL",
    "Eastern Fantasy",
    "Eastern Romance",
    "Drama",
    "GL",
    "LGBTQ+",
    "Slice of Life",
    "Comedy",
    "Horror",
    "Mystery",
    "Sci-Fi",
];
const STATES: [&str; 3] = ["All", "Ongoing", "Completed"];
const SORT: [&str; 3] = ["Hottest", "Best-rated", "Newest"];
pub struct Locale {
    pub code: u8,
    prefix: &'static str,
    genres: [&'static str; 15],
    pub states: [&'static str; 3],
    sorts: [&'static str; 3],
}
pub fn locale(lang: &str) -> ResultOf<Locale> {
    Ok(match lang {
        "en" => Locale {
            code: 0,
            prefix: "Genres",
            genres: GENRES,
            states: STATES,
            sorts: SORT,
        },
        "fr" => Locale {
            code: 5,
            prefix: "Genres",
            genres: [
                "Tous",
                "Amour",
                "Action",
                "Fantaisie",
                "BL",
                "Fantaisie orientale",
                "Amour orientale",
                "Drame",
                "",
                "",
                "",
                "Comédie",
                "",
                "",
                "Science-fiction",
            ],
            states: ["Tous", "Sérialisé", "Terminé"],
            sorts: ["Top", "Mieux notés", "Nouveautés"],
        },
        "pt" => Locale {
            code: 6,
            prefix: "Gêneros",
            genres: [
                "Todos",
                "Romance",
                "Ação",
                "Fantasia",
                "BL",
                "Fantasia Oriental Antiga",
                "Romance Oriental Antigo",
                "Drama",
                "",
                "",
                "",
                "Humor",
                "",
                "",
                "Ficção",
            ],
            states: ["Todos", "Em série", "Concluído"],
            sorts: ["Mais populares", "Mais avaliados", "Mais recentes"],
        },
        "es" => Locale {
            code: 7,
            prefix: "Géneros",
            genres: [
                "Todos",
                "Romance",
                "Acción",
                "Fantasía",
                "BL",
                "Fantasía Oriental",
                "Romance Oriental",
                "Drama",
                "",
                "",
                "",
                "Comedia",
                "",
                "",
                "Ciencia Ficción",
            ],
            states: ["Todos", "En curso", "Terminado"],
            sorts: ["Populares", "Mejor calificados", "Más nuevos"],
        },
        "id" => Locale {
            code: 1,
            prefix: "Genre",
            genres: [
                "Semua",
                "Romantis",
                "Aksi",
                "Fantasi",
                "Boys' Love",
                "Fantasi Asia",
                "Romantis Asia",
                "Drama",
                "",
                "",
                "",
                "Komedi",
                "",
                "",
                "Sci-Fi",
            ],
            states: ["Semua", "Berlangsung", "Tamat"],
            sorts: ["Terpopuler", "Rating Tertinggi", "Terbaru"],
        },
        _ => return Err(DENIED.into()),
    })
}
pub fn filters() -> Vec<FilterDef> {
    let select = |id: &str, label: &str, options: &[&str]| FilterDef::Select {
        id: id.into(),
        label: label.into(),
        options: options.iter().map(|s| s.to_string()).collect(),
    };
    vec![
        LANG.definition(),
        select("genre", "Genre", &GENRES),
        select("status", "Status", &STATES),
        select("sort", "Sort", &SORT),
    ]
}
fn segment(s: &str) -> String {
    let clean = s
        .chars()
        .filter(|c| !c.is_ascii_punctuation())
        .collect::<String>()
        .to_lowercase();
    enc(&clean.split_whitespace().collect::<Vec<_>>().join("-"))
}
fn unflatten(data: &[Value], idx: i64, depth: usize, budget: &mut usize) -> ResultOf<Value> {
    if depth > 24 {
        return Err(LIMIT.into());
    }
    *budget = budget.checked_sub(64).ok_or(LIMIT)?;
    if idx < 0 {
        return Ok(Value::Null);
    }
    let row = data.get(idx as usize).ok_or(INVALID)?;
    match row {
        Value::Array(arr) => arr
            .iter()
            .map(|v| unflatten(data, v.as_i64().ok_or(INVALID)?, depth + 1, budget))
            .collect::<ResultOf<Vec<_>>>()
            .map(Value::Array),
        Value::Object(fields) => {
            let mut out = serde_json::Map::new();
            for (k, v) in fields {
                *budget = budget.checked_sub(k.len()).ok_or(LIMIT)?;
                out.insert(
                    k.to_owned(),
                    unflatten(data, v.as_i64().ok_or(INVALID)?, depth + 1, budget)?,
                );
            }
            Ok(Value::Object(out))
        }
        _ => {
            if let Some(s) = row.as_str() {
                *budget = budget.checked_sub(s.len()).ok_or(LIMIT)?;
            }
            Ok(row.clone())
        }
    }
}
pub fn list(lang: &str, listing: &str, p: u32, fields: &[FilterValue]) -> ResultOf<Value> {
    let l = locale(lang)?;
    let pick = |id: &str, options: &[&str]| -> ResultOf<usize> {
        if listing != "search" {
            return Ok(0);
        }
        let Some(v) = fields.iter().find(|v| v.id == id) else {
            return Ok(0);
        };
        options
            .iter()
            .position(|s| *s == v.value)
            .ok_or_else(|| INVALID.into())
    };
    let genre = l.genres[pick("genre", &GENRES)?];
    if genre.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    let status = l.states[pick("status", &STATES)?];
    let sort = l.sorts[if listing == "latest" {
        2
    } else {
        pick("sort", &SORT)?
    }];
    let path = [l.prefix, genre, status, sort]
        .into_iter()
        .map(segment)
        .collect::<Vec<_>>()
        .join("/");
    let d = Node::parse(&get(&format!("{}/{lang}/{path}/{p}", SITE.base()))?)?;
    let script = d
        .select_first("script#__NUXT_DATA__")?
        .ok_or(INVALID)?
        .outer_html();
    let raw = script
        .split_once('>')
        .and_then(|v| v.1.rsplit_once("</script>"))
        .ok_or(INVALID)?
        .0;
    let data: Vec<Value> = serde_json::from_str(raw).map_err(|_| INVALID)?;
    let idx = data
        .iter()
        .position(|v| v.get("list").is_some() && v.get("pagination").is_some())
        .ok_or(INVALID)?;
    let mut budget = 3 * 1024 * 1024;
    unflatten(&data, idx as i64, 0, &mut budget)
}
