//! FansubsCat.kt and Dto.kt, Keiyoushi 79b9d048914d, Apache-2.0.
use mihon_illustrated::*;
use omnira_source_sdk::{simple::encode_query_component as enc, templates::catalog::Select};
use serde_json::Value;
use std::marker::PhantomData;

pub trait Config: Default {
    fn site() -> &'static Site;
}

#[derive(Default)]
pub struct Family<C: Config>(PhantomData<C>);

const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tipus",
    options: &[
        ("Tots", "all"),
        ("One-shots", "oneshot"),
        ("Serialitzats", "serialized"),
    ],
};
const STATE: &[(&str, i32)] = &[
    ("Completat", 1),
    ("En procés", 2),
    ("Parcialment completat", 3),
    ("Abandonat", 4),
    ("Cancel·lat", 5),
];
const DEMOGRAPHY: &[(&str, i32)] = &[
    ("Infantil", 35),
    ("Josei", 27),
    ("Seinen", 12),
    ("Shōjo", 16),
    ("Shōnen", 1),
    ("No definida", -1),
];
const GENRE: &[(&str, i32)] = &[
    ("Acció", 4),
    ("Amor", 7),
    ("Amor entre noies", 38),
    ("Amor entre nois", 23),
    ("Avantguardisme", 31),
    ("Aventura", 6),
    ("Ciència-ficció", 10),
    ("Comèdia", 2),
    ("De prestigi", 47),
    ("Drama", 3),
    ("Ecchi", 19),
    ("Erotisme", 46),
    ("Esports", 20),
    ("Fantasia", 5),
    ("Gastronomia", 48),
    ("Hentai", 34),
    ("Misteri", 11),
    ("Sobrenatural", 8),
    ("Suspens", 17),
    ("Terror", 21),
    ("Vida quotidiana", 42),
];
const THEME: &[(&str, i32)] = &[
    ("Animals de companyia", 71),
    ("Antropomorfisme", 50),
    ("Arts escèniques", 70),
    ("Arts marcials", 18),
    ("Arts visuals", 81),
    ("Canvi de gènere màgic", 64),
    ("Comèdia de gags", 56),
    ("Crim organitzat", 68),
    ("Cultura otaku", 69),
    ("Curses", 30),
    ("Delinqüència", 54),
    ("Detectivesc", 43),
    ("Educatiu", 55),
    ("Escolar", 9),
    ("Espai", 39),
    ("Esports d’equip", 77),
    ("Esports de combat", 53),
    ("Harem", 25),
    ("Harem invers", 73),
    ("Històric", 15),
    ("Idols femenines", 59),
    ("Idols masculins", 60),
    ("Indústria de l’entreteniment", 75),
    ("Isekai", 61),
    ("Joc d’alt risc", 58),
    ("Joc d’estratègia", 33),
    ("Laboral", 82),
    ("Mecha", 29),
    ("Medicina", 66),
    ("Memòries", 67),
    ("Militar", 22),
    ("Mitologia", 32),
    ("Música", 26),
    ("Noies màgiques", 65),
    ("Paròdia", 36),
    ("Personatges adults", 49),
    ("Personatges bufons", 51),
    ("Polígon amorós", 63),
    ("Psicològic", 13),
    ("Puericultura", 52),
    ("Reencarnació", 72),
    ("Relaxant", 62),
    ("Rerefons romàntic", 74),
    ("Samurais", 37),
    ("Sang i fetge", 57),
    ("Superpoders", 40),
    ("Supervivència", 76),
    ("Tirana", 80),
    ("Transformisme", 45),
    ("Vampirs", 41),
    ("Viatges en el temps", 78),
    ("Videojocs", 79),
];

fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 150
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn api(site: &Site, path: &str) -> ResultOf<Value> {
    let data = get(&format!("{}/manga/{path}", site.origins[1]))?;
    let mut wrapper: Value = serde_json::from_str(&data).map_err(|_| INVALID)?;
    Ok(wrapper["result"].take())
}

fn book(site: &Site, row: &Value) -> ResultOf<BookItem> {
    let slug = row["slug"].as_str().filter(|s| token(s)).ok_or(INVALID)?;
    Ok(BookItem {
        key: slug.into(),
        title: row["name"].as_str().ok_or(INVALID)?.into(),
        author: row["author"].as_str().map(String::from),
        cover_url: row["thumbnail_url"]
            .as_str()
            .and_then(|s| site.image(s).ok()),
    })
}

fn search(site: &Site, page: u32, q: &str, fields: &[FilterValue]) -> ResultOf<String> {
    let mut path = format!(
        "search/{page}?type={}",
        TYPE.selected(fields)?.unwrap_or("all")
    );
    for (param, table) in [
        ("status", STATE),
        ("demographies", DEMOGRAPHY),
        ("genres", GENRE),
        ("themes", THEME),
    ] {
        let Some(field) = fields.iter().find(|f| f.id == param) else {
            continue;
        };
        if param == "demographies" && site.nsfw {
            return Err(INVALID.into());
        }
        for tag in field
            .value
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let exclude = tag.starts_with('-');
            let name = tag.trim_start_matches('-').trim();
            let (_, id) = table
                .iter()
                .find(|(s, _)| s.to_lowercase() == name.to_lowercase())
                .ok_or(INVALID)?;
            if param == "genres" && *id == 34 && !site.nsfw {
                return Err(DENIED.into());
            }
            let suffix = match (param, exclude) {
                ("genres" | "themes", true) => "_exclude",
                ("genres" | "themes", false) => "_include",
                (_, true) => return Err(INVALID.into()),
                _ => "",
            };
            path.push_str(&format!("&{param}{suffix}%5B%5D={id}"));
        }
    }
    if !q.is_empty() {
        path.push_str(&format!("&query={}", enc(q)));
    }
    Ok(path)
}

impl<C: Config> Reader for Family<C> {
    fn site(&self) -> &'static Site {
        C::site()
    }

    fn filters(&self) -> Vec<FilterDef> {
        let input = |id: &str, label: &str| FilterDef::Text {
            id: id.into(),
            label: label.into(),
        };
        let mut fields = vec![TYPE.definition(), input("status", "Estat")];
        if !self.site().nsfw {
            fields.push(input("demographies", "Demografies"));
        }
        fields.push(input("genres", "Gèneres (- per excloure)"));
        fields.push(input("themes", "Temàtiques (- per excloure)"));
        fields
    }

    fn browse(
        &self,
        listing: &str,
        q: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        let path = match listing {
            "popular" => format!("popular/{page}"),
            "latest" => format!("recent/{page}"),
            _ => search(self.site(), page, q, filters)?,
        };
        let rows = api(self.site(), &path)?;
        let books = rows
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|row| book(self.site(), row))
            .collect::<ResultOf<Vec<_>>>()?;
        Ok(BookPage {
            has_next_page: books.len() >= 20,
            books,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        if !token(key) {
            return Err(DENIED.into());
        }
        let row = api(self.site(), &format!("details/{key}"))?;
        let item = book(self.site(), &row)?;
        if item.key != key {
            return Err(DENIED.into());
        }
        Ok(BookDetails {
            key: key.into(),
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            description: row["synopsis"].as_str().map(String::from),
            genres: row["genres"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(String::from)
                .collect(),
            status: row["status"].as_str().map(String::from),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        if !token(key) {
            return Err(DENIED.into());
        }
        let rows = api(self.site(), &format!("chapters/{key}"))?;
        let mut chapters = vec![];
        for row in rows.as_array().ok_or(INVALID)?.iter().rev() {
            let raw = row["id"].as_str().ok_or(INVALID)?;
            let id = raw.rsplit('/').next().filter(|s| token(s)).ok_or(INVALID)?;
            let title = row["title"].as_str().ok_or(INVALID)?;
            let team = row["fansub"].as_str().ok_or(INVALID)?;
            chapters.push(ChapterItem {
                key: chapter_key(key, id),
                title: format!("{title} [{team}]"),
                number: row["number"]
                    .as_f64()
                    .map(|v| v as f32)
                    .filter(|n| n.is_finite()),
                date_upload: row["created"].as_i64(),
            });
        }
        Ok(chapters)
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|c| c.key == key) {
            return Err(DENIED.into());
        }
        let id = key.rsplit('/').next().ok_or(DENIED)?;
        let rows = api(self.site(), &format!("pages/{id}"))?;
        rows.as_array()
            .ok_or(INVALID)?
            .iter()
            .map(|row| {
                row["url"]
                    .as_str()
                    .map(String::from)
                    .ok_or_else(|| INVALID.into())
            })
            .collect()
    }
}
