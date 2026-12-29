use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("Популярное", "views"),
        ("Дата обновления", "updatedAt"),
        ("Дата добавления", "createdAt"),
        ("Рейтинг", "averageRating"),
        ("По алфавиту", "name"),
        ("Год выпуска", "releaseYear"),
        ("Кол-во глав", "totalChapters"),
    ],
};
const DIR: Select<'static> = Select {
    id: "dir",
    label: "Порядок",
    options: &[("По убыванию", "desc"), ("По возрастанию", "asc")],
};
const ADULT: Select<'static> = Select {
    id: "adult",
    label: "18+",
    options: &[("Скрыть", ""), ("Показать", "show")],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Тип",
    options: &[
        ("Все", ""),
        ("Манга", "manga"),
        ("Манхва", "manhwa"),
        ("Маньхуа", "manhua"),
        ("Комикс", "comic"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Статус",
    options: &[
        ("Любой", ""),
        ("Онгоинг", "ongoing"),
        ("Завершён", "completed"),
        ("Приостановлен", "pause"),
    ],
};

#[derive(Default)]
pub struct Preferences;

impl Profile for Preferences {
    fn index_title(path: &str) -> ResultOf<Option<String>> {
        let title = detail(path)?;
        Ok(Some(required(&title["name"])?.to_owned()))
    }

    fn fields() -> Vec<Field> {
        vec![Field {
            key: "pref_show_adult".into(),
            kind: "switch".into(),
            label: "Показывать контент 18+".into(),
            defaults: vec!["false".into()],
            ..Field::default()
        }]
    }
}

fn show_adult() -> bool {
    settings::get("pref_show_adult").as_deref() == Some("true")
}

fn public(row: &Value) -> bool {
    // Both flags are optional in ChapterDto. Malformed flags are not defaults.
    row.get("isPublished").is_none_or(|v| v == true) && row.get("isPaid").is_none_or(|v| v == false)
}

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIR.definition(),
        ADULT.definition(),
        KIND.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанры".into(),
        },
    ]
}

const GENRES: &[&str] = &[
    "Азартные игры",
    "Алхимия",
    "Альтернативное настоящее",
    "Амнезия / Потеря памяти",
    "Ангелы",
    "Антигерой",
    "Апокалиптический",
    "Аристократия",
    "Армия",
    "Артефакты",
    "Безумие",
    "Бейсбол",
    "Бог",
    "Боги",
    "Боевик",
    "Боевое",
    "Боевые искусства",
    "Бои на мечах",
    "Борьба за власть",
    "Будущее",
    "Вампиры",
    "Ведьма",
    "Видеоигры",
    "Виртуальная реальность",
    "Владыка демонов",
    "Военный",
    "Война",
    "Волшебник / Маг",
    "Волшебные существа",
    "Всесильный главный герой",
    "Выживание",
    "Гарем",
    "Геймеры",
    "Героическое фэнтези",
    "Гильдии",
    "Главная героиня",
    "Главный герой мужчина",
    "Гоблины",
    "Горничная",
    "Городское фэнтези",
    "Гурман",
    "Гэг-юмор",
    "Гяру",
    "Девочки-волшебницы",
    "Девушки-монстры",
    "Демоны",
    "Детектив",
    "Дзёсей",
    "Драконы",
    "Драма",
    "Дружба",
    "Жестокий мир",
    "Завоевание мира",
    "Зверолюди",
    "Злодейка",
    "Зомби",
    "Игровые элементы",
    "Игры",
    "Империи",
    "Исекай",
    "Исторический",
    "История",
    "Киберпанк",
    "Комедия",
    "Королевские дела",
    "Космос",
    "Криминал / Преступники",
    "Кровь",
    "Культивация",
    "Легендарное оружие",
    "Магическая академия",
    "Магические существа",
    "Магия",
    "Мафия",
    "Медицина",
    "Месть",
    "Меха",
    "Милфы",
    "Мистика",
    "Монстры",
    "Мурим",
    "Навыки",
    "Наёмники",
    "Насилие",
    "Научная фантастика",
    "Нежить",
    "Ниндзя",
    "Обмен телами",
    "Огнестрельное оружие",
    "Отношения",
    "Офисные работники",
    "Пародия",
    "Перерождение",
    "Подземелье",
    "Политика",
    "Полиция",
    "Постапокалиптический",
    "Психологическое",
    "Путешествие во времени",
    "Рабы",
    "Ранги силы",
    "Регрессия",
    "Реинкарнация",
    "Робот",
    "Романтика",
    "Рыцари",
    "Самурай",
    "Сверхъестественное",
    "Сёдзё",
    "Секс",
    "Сёнэн",
    "Система",
    "Скрытие личности",
    "Спасение мира",
    "Спорт",
    "Средневековье",
    "Старшая школа",
    "Супер сила",
    "Супергерои",
    "Сэйнэн",
    "Сянься",
    "Трагедия",
    "Триллер",
    "Ужасы",
    "Умный главный герой",
    "Управление территорией",
    "Учитель",
    "Фантастика",
    "Фехтование",
    "Философия",
    "Фэнтези",
    "Хентай",
    "Хоррор",
    "Хулиганы",
    "Цундэрэ",
    "Шантаж",
    "Школа",
    "Школьная жизнь",
    "Шоу-бизнес",
    "Экшен",
    "Элементы юмора",
    "Эльфы",
    "Эротика",
    "Этти",
    "Якудза",
    "Яндере",
    "Япония",
];
const CDN: &str = "https://tomilolib.s3.regru.cloud";

fn media(raw: &str) -> ResultOf<String> {
    let url = image(CDN, raw)?;
    for base in [CDN, SITE] {
        if let Some(path) = url.strip_prefix(&format!("{base}/uploads/")) {
            return image(CDN, &format!("/{path}"));
        }
    }
    Ok(url)
}

fn key(row: &Value) -> ResultOf<String> {
    let path = format!("{}/{}", required(&row["slug"])?, required(&row["_id"])?);
    validate(&path)?;
    Ok(path)
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (slug, id) = path.split_once('/').ok_or(DENIED)?;
    work_path(slug, "")?;
    work_path(id, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut params = vec![format!("page={n}&limit=30")];
    if let Some(sort) = match mode {
        "popular" => Some("views"),
        "latest" => Some("updatedAt"),
        _ => None,
    } {
        params.insert(0, format!("sortBy={sort}&order=desc"));
    } else {
        if !q.is_empty() {
            params.push(format!("search={}", encode(q)));
        }
        for (key, opt) in [("type", KIND), ("status", STATUS)] {
            if let Some(v) = opt.selected(filters)?.filter(|s| !s.is_empty()) {
                params.push(format!("{key}={}", encode(v)));
            }
        }
        for term in filter_text(filters, "genres")
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !GENRES.contains(&term) {
                return Err(UNSUPPORTED.into());
            }
            params.push(format!("genres={}", encode(term)));
        }
        let sort = SORT.selected(filters)?.unwrap_or("views");
        let order = DIR.selected(filters)?.unwrap_or("desc");
        params.push(format!("sortBy={sort}&order={order}"));
    }
    let response = xhr_json(&format!("{SITE}/api/titles?{}", params.join("&")))?;
    let data = &response["data"];
    let show = show_adult() && ADULT.selected(filters)?.is_none_or(|value| value == "show");
    let mut books = vec![];
    for row in array(&data["titles"])? {
        if !show && row.get("isAdult").is_some_and(|v| v != false) {
            continue;
        }
        let src = row["coverImage"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(media)
            .transpose()?;
        books.push(book(&key(row)?, required(&row["name"])?, src.as_deref())?);
    }
    let pg = &data["pagination"];
    Ok(BookPage {
        books,
        has_next_page: pg["page"].as_u64().unwrap_or(1) < pg["pages"].as_u64().unwrap_or(1),
    })
}

fn detail(path: &str) -> ResultOf<Value> {
    let (_, id) = path.split_once('/').ok_or(DENIED)?;
    let mut response = xhr_json(&format!("{SITE}/api/titles/{id}"))?;
    let row = response["data"].take();
    if key(&row)? != path || (!show_adult() && row.get("isAdult").is_some_and(|v| v != false)) {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = detail(path)?;
    let people = ["author", "artist"]
        .iter()
        .filter_map(|key| row[*key].as_str())
        .collect::<Vec<_>>();
    let src = row["coverImage"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(media)
        .transpose()?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        cover_url: cover(src.as_deref()),
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        description: row["description"].as_str().map(str::to_owned),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let (_, id) = path.split_once('/').ok_or(DENIED)?;
    let response = xhr_json(&format!(
        "{SITE}/api/chapters?titleId={id}&page={n}&limit=200"
    ))?;
    let data = &response["data"];
    let mut chapters = vec![];
    let mut dates = vec![];
    for row in array(&data["chapters"])? {
        if !public(row) {
            continue;
        }
        if row.get("titleId").is_some_and(|v| v != id) {
            return Err(DENIED.into());
        }
        let id = required(&row["_id"])?;
        work_path(id, "")?;
        let number = row["chapterNumber"]
            .as_f64()
            .map(|n| n as f32)
            .filter(|n| n.is_finite());
        let name = match (
            row["name"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
            number,
        ) {
            (Some(label), _) => label.to_owned(),
            (None, Some(n)) => format!("Глава {n}"),
            _ => return Err(BAD.into()),
        };
        dates.push(row["releaseDate"].as_str().unwrap_or_default().to_owned());
        chapters.push(chapter(path, id, &name, number)?);
    }
    upload_dates(&mut chapters, &dates);
    chapters.sort_by(|a, b| {
        b.number
            .partial_cmp(&a.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let has_next_page = u64::from(n) < data["pagination"]["pages"].as_u64().unwrap_or(1);
    Ok(ChapterPage {
        chapters,
        has_next_page,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let response = xhr_json(&format!("{SITE}/api/chapters/{id}"))?;
    let data = &response["data"];
    let (_, parent) = path.split_once('/').ok_or(DENIED)?;
    if !public(data)
        || data.get("_id").is_some_and(|v| v != id)
        || data.get("titleId").is_some_and(|v| v != parent)
    {
        return Err(DENIED.into());
    }
    let urls = array(&data["pages"])?
        .iter()
        .map(|v| media(required(v)?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
