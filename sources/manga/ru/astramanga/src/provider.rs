use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("По популярности", "popularity"),
        ("По рейтингу", "rating"),
        ("По просмотрам", "view_count"),
        ("По количеству глав", "chapter_count"),
        ("По дате выхода", "released_on"),
        ("По дате обновления", "updated_at"),
        ("По дате добавления", "created_at"),
        ("По названию", "name"),
    ],
};
const DIRECTION: Select<'static> = Select {
    id: "direction",
    label: "Порядок",
    options: &[("По убыванию", "desc"), ("По возрастанию", "asc")],
};
const KIND: Select<'static> = Select {
    id: "kind",
    label: "Тип",
    options: &[
        ("Все", ""),
        ("Манга", "manga"),
        ("Манхва", "manhwa"),
        ("Маньхуа", "manhua"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Статус",
    options: &[
        ("Любой", ""),
        ("Онгоинг", "ongoing"),
        ("Завершён", "completed"),
        ("Приостановлен", "paused"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        DIRECTION.definition(),
        KIND.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанры +".into(),
        },
        FilterDef::Text {
            id: "exclude_genres".into(),
            label: "Жанры −".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Теги +".into(),
        },
        FilterDef::Text {
            id: "exclude_tags".into(),
            label: "Теги −".into(),
        },
    ]
}

const GENRES: &[(&str, &str)] = &[
    ("Аниме", "1"),
    ("Антиутопия", "2"),
    ("Апокалиптический", "3"),
    ("Арт", "4"),
    ("Безумие", "5"),
    ("Боевик", "6"),
    ("Боевые искусства", "7"),
    ("Вестерн", "8"),
    ("Военное", "9"),
    ("Выживание", "10"),
    ("Гарем", "11"),
    ("Героическое фэнтези", "12"),
    ("Гуро", "13"),
    ("Гэг-юмор", "14"),
    ("Детектив", "15"),
    ("Детское", "16"),
    ("Дзёсей", "17"),
    ("Драма", "18"),
    ("Завоевание мира", "19"),
    ("Исекай", "20"),
    ("Искусство", "21"),
    ("Исторический", "22"),
    ("Киберпанк", "23"),
    ("Кодомо", "24"),
    ("Комедия", "25"),
    ("Космос", "26"),
    ("Криминал / Преступники", "27"),
    ("Кулинария", "28"),
    ("Культивация", "29"),
    ("Литрес", "30"),
    ("Махо-сёдзё", "31"),
    ("Меха", "32"),
    ("Мистика", "33"),
    ("Мифология", "34"),
    ("Мурим", "35"),
    ("Научная фантастика", "36"),
    ("Образовательная литература", "131"),
    ("Обратный Гарем", "37"),
    ("Омегаверс", "38"),
    ("Пародия", "39"),
    ("Повседневность", "40"),
    ("Постапокалипсис", "41"),
    ("Приключения", "42"),
    ("Психология", "43"),
    ("Регрессия", "44"),
    ("Рисование", "45"),
    ("Романтика", "46"),
    ("Самурайский боевик", "47"),
    ("Сверхъестественное", "48"),
    ("Сёдзе", "49"),
    ("Сёнен", "50"),
    ("Спорт", "51"),
    ("Средневековье", "52"),
    ("Стимпанк", "53"),
    ("Сэйнэн", "54"),
    ("Сянься", "55"),
    ("Трагедия", "56"),
    ("Триллер", "57"),
    ("Ужасы", "58"),
    ("Фантастика", "59"),
    ("Философия", "60"),
    ("Фэнтези", "61"),
    ("Школьная жизнь", "62"),
    ("Экшен", "63"),
    ("Элементы юмора", "64"),
    ("Юмор", "65"),
];
const TAGS: &[(&str, &str)] = &[
    ("Astramanga Verified", "136"),
    ("Азартные игры", "1"),
    ("Алхимия", "2"),
    ("Ангел", "3"),
    ("Антигерой", "4"),
    ("Аристократия", "5"),
    ("Армия", "6"),
    ("Артефакты", "7"),
    ("Бог", "8"),
    ("Бои на мечах", "10"),
    ("Борьба за власть", "11"),
    ("Брат/сестра", "12"),
    ("Будущее", "13"),
    ("Вампир", "15"),
    ("Ведьма", "16"),
    ("Видеоигры", "17"),
    ("Виртуальная реальность", "18"),
    ("Владыка демонов", "19"),
    ("Война", "20"),
    ("Волшебник / Маг", "21"),
    ("Волшебные существа", "22"),
    ("В основном взрослые", "14"),
    ("Воспоминания из другого мира", "23"),
    ("ГГ женщина", "24"),
    ("ГГ имба", "26"),
    ("ГГ мужчина", "25"),
    ("ГГ не человек", "27"),
    ("Геймеры", "28"),
    ("Гендерная интрига", "127"),
    ("Гильдии", "29"),
    ("Глупый ГГ", "131"),
    ("Гоблин", "30"),
    ("Горничная", "31"),
    ("Грузовик-сан", "32"),
    ("Гурман", "33"),
    ("Гяру", "34"),
    ("Девочки-волшебницы", "35"),
    ("Демонесса", "37"),
    ("Демоны", "36"),
    ("Драконы", "38"),
    ("Дружба", "39"),
    ("Есть аниме-адаптация", "40"),
    ("Жестокий мир", "41"),
    ("Животные компаньоны", "42"),
    ("Зверолюди", "43"),
    ("Злодейка", "44"),
    ("Злой дух", "45"),
    ("Зомби", "46"),
    ("Игра с высокими ставками", "47"),
    ("Игровые элементы", "48"),
    ("Игры", "49"),
    ("Идол", "50"),
    ("ИИ", "135"),
    ("Империи", "51"),
    ("Квесты", "52"),
    ("Китайская одежда", "53"),
    ("Командный спорт", "54"),
    ("Кровь", "55"),
    ("Кроссдрессинг", "128"),
    ("Культура Отаку", "56"),
    ("лгбт на втором плане", "132"),
    ("Легендарное оружие", "57"),
    ("Любовный многоугольник", "59"),
    ("Магическая академия", "60"),
    ("Магия", "61"),
    ("Мафия", "62"),
    ("Медицина", "63"),
    ("Месть", "64"),
    ("Милые девушки", "65"),
    ("Молодой ГГ", "66"),
    ("Монстр", "67"),
    ("Монстродевушка", "68"),
    ("Музыка", "69"),
    ("Навыки / Способности", "70"),
    ("навязчивая любовь", "71"),
    ("Наёмник", "72"),
    ("Насилие / Жестокость", "73"),
    ("Недоразумения", "74"),
    ("Нежить", "75"),
    ("Ниндзя", "76"),
    ("Обмен телами", "77"),
    ("Оборотни", "78"),
    ("Обратный мир", "134"),
    ("Огнестрельное оружие", "79"),
    ("Офисные работники", "80"),
    ("Официант", "81"),
    ("Пират", "82"),
    ("Подземелье", "83"),
    ("Политика", "84"),
    ("Политический роман", "85"),
    ("Полиция", "86"),
    ("Полноцветный", "262"),
    ("Потеря памяти", "98"),
    ("Преступления", "87"),
    ("Призрак", "88"),
    ("Путешествия во времени", "89"),
    ("Раб", "90"),
    ("Работа", "91"),
    ("Развитие личности", "92"),
    ("Разумные расы", "93"),
    ("Ранги силы", "94"),
    ("Реинкарнация", "95"),
    ("Робот", "96"),
    ("Рыцарь", "97"),
    ("Самурай", "99"),
    ("Свадьба", "100"),
    ("Сводная Сестра/Брат", "133"),
    ("Система", "101"),
    ("Сокрытие личности", "102"),
    ("Спасение мира", "103"),
    ("Спортивное тело", "104"),
    ("Супергерои", "106"),
    ("Супер сила", "105"),
    ("Традиционные игры", "107"),
    ("Умный ГГ", "109"),
    ("Упоротость", "110"),
    ("Управление территорией", "111"),
    ("Учебное заведение", "112"),
    ("Учитель", "113"),
    ("Фермерство", "114"),
    ("Хентай", "124"),
    ("Хикикомори", "115"),
    ("Холодное оружие", "116"),
    ("Шантаж", "117"),
    ("Школа", "118"),
    ("Шоу-бизнес", "119"),
    ("Эльф", "120"),
    ("Эротика", "125"),
    ("Этти", "126"),
    ("юри", "130"),
    ("Якудза", "121"),
    ("Яндере", "122"),
    ("яой", "129"),
    ("Япония", "123"),
];

const API: &str = "https://api.astramanga.org/api/v1";

fn poster(row: &Value) -> Option<String> {
    let path = row["cover_image"]
        .as_str()
        .or(row["cover_versions"]["mid"].as_str())
        .or(row["cover_versions"]["high"].as_str())?;
    cover(Some(&format!(
        "{SITE}/media/{}",
        path.trim_start_matches('/')
    )))
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        let path = format!("manga/{}", raw.split(['/', '?', '#']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let sort = if mode == "latest" {
        "updated_at"
    } else {
        SORT.selected(filters)?.unwrap_or("popularity")
    };
    let sign = if DIRECTION.selected(filters)? == Some("asc") {
        ""
    } else {
        "-"
    };
    let mut url = format!("{API}/search?sort={sign}{sort}");
    for (key, options) in [
        ("genres", GENRES),
        ("exclude_genres", GENRES),
        ("tags", TAGS),
        ("exclude_tags", TAGS),
    ] {
        for term in filter_text(filters, key)
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let (_, id) = options
                .iter()
                .find(|(name, id)| *name == term || *id == term)
                .ok_or(UNSUPPORTED)?;
            url.push_str(&format!("&{key}={id}"));
        }
    }
    for (key, opt) in [("type", KIND), ("status", STATUS)] {
        if let Some(v) = opt.selected(filters)?.filter(|v| !v.is_empty()) {
            url.push_str(&format!("&{key}={v}"));
        }
    }
    if !q.is_empty() {
        url.push_str(&format!("&query={}", encode(q.trim())));
    }
    url.push_str(&format!("&page={n}&page_size=30"));
    let data = xhr_json(&url)?;
    let v = &data["data"];
    let mut books = vec![];
    for row in array(&v["titles"])? {
        let path = format!("manga/{}", required(&row["slug"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["name"])?,
            poster(row).as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: v["current_page"].as_u64().unwrap_or(1)
            < v["total_pages"].as_u64().unwrap_or(0),
    })
}

fn detail(path: &str) -> ResultOf<Value> {
    let slug = path.strip_prefix("manga/").ok_or(DENIED)?;
    let mut data = xhr_json(&format!("{API}/titles/{slug}"))?;
    if data["data"]["slug"] != slug {
        return Err(DENIED.into());
    }
    Ok(data["data"].take())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = detail(path)?;
    let mut genres = vec![];
    if let Some(kind) = row["type"].as_str() {
        genres.push(
            match kind {
                "manga" => "Манга",
                "manhwa" => "Манхва",
                "manhua" => "Маньхуа",
                "comics" => "Комикс",
                value => value,
            }
            .to_owned(),
        );
    }
    for group in ["genres", "tags"] {
        for item in row[group].as_array().into_iter().flatten() {
            if let Some(name) = item["name"].as_str().filter(|s| !s.is_empty())
                && !genres.iter().any(|g| g == name)
            {
                genres.push(name.into());
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])?.into(),
        genres,
        cover_url: poster(&row),
        author: row["publishing_house"]["name"]
            .as_str()
            .or(row["publishers"][0]["name"].as_str())
            .map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        status: row["status"].as_str().map(str::to_owned),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<Index> {
    let mut publication = Publication::default();
    let title = detail(path)?["id"].as_u64().ok_or(BAD)?;
    let v = xhr_json(&format!("{API}/titles/{title}/branches"))?;
    let mut chapters = vec![];
    let mut dates = vec![];
    let branches = array(&v["data"]["branches"])?;
    if branches.len() > 8 {
        return Err(LIMIT.into());
    }
    for branch in branches {
        let id = branch["id"].as_u64().ok_or(BAD)?;
        if branch["count_chapters"].as_u64().unwrap_or(0) > 4096 {
            return Err(LIMIT.into());
        }
        let data = xhr_json(&format!(
            "{API}/branches/{id}/chapters?page=1&page_size=5000"
        ))?;
        for row in array(&data["data"]["items"])? {
            if chapters.len() >= 4096 {
                return Err(LIMIT.into());
            }
            let chapter_id = row["id"].as_u64().ok_or(BAD)?;
            let number = row["number"].as_f64().unwrap_or_default();
            let mut label = row["volume_number"]
                .as_u64()
                .map(|v| format!("Том {v} "))
                .unwrap_or_default();
            label.push_str(&format!("Глава {number}"));
            if let Some(name) = row["name"].as_str().filter(|s| {
                !s.is_empty()
                    && !s
                        .strip_prefix("Глава ")
                        .is_some_and(|n| n.parse::<f64>().is_ok())
            }) {
                label.push_str(&format!(" — {name}"));
            }
            if let Some(team) = branch["name"].as_str().filter(|s| !s.is_empty()) {
                label.push_str(&format!(" [{team}]"));
            }
            let entry = chapter(
                path,
                &format!("{number}/{chapter_id}"),
                &label,
                Some(number as f32),
            )?;
            publication.credit(&entry, branch["name"].as_str());
            dates.push(row["published_at"].as_str().unwrap_or_default().to_owned());
            chapters.push(entry);
        }
    }
    upload_dates(&mut chapters, &dates);
    chapters.sort_by(|a, b| {
        b.number
            .unwrap_or_default()
            .total_cmp(&a.number.unwrap_or_default())
            .then_with(|| b.date_upload.cmp(&a.date_upload))
    });
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let (_, id) = id.split_once('/').ok_or(DENIED)?;
    let data = xhr_json(&format!("{API}/chapters/{}/pages", decimal(id)?))?;
    // Sliced strips can have non-sequential page_number values. Array order is authoritative.
    let urls = array(&data["data"]["pages"])?
        .iter()
        .map(|v| image(SITE, required(&v["image_url"])?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
