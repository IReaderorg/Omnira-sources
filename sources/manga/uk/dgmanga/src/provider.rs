use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортувати за",
    options: &[
        ("Рейтингом", "rating"),
        ("Популярністю", "popular"),
        ("Оновленням", "updated"),
        ("Алфавітом", "alphabetical"),
    ],
};
const TYPE: Select<'static> = Select {
    id: "type",
    label: "Тип",
    options: &[
        ("Всі", ""),
        ("Манґа", "manga"),
        ("Манхва", "manhwa"),
        ("Маньхва", "manhua"),
        ("Вестерн", "western"),
        ("Мальопис", "Мальописи"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Статус тайтлу",
    options: &[
        ("Будь-який статус", ""),
        ("Видається", "Видається"),
        ("Завершено", "Завершено"),
        ("Анонс", "Анонс"),
        ("Призупинено", "Призупинено"),
    ],
};
const TRANSLATION_STATUS: Select<'static> = Select {
    id: "translation_status",
    label: "Статус перекладу",
    options: &[
        ("Будь-який статус", ""),
        ("Перекладається", "Перекладається"),
        ("Завершено", "Завершено"),
        ("Покинуто", "Покинуто"),
    ],
};
const LICENSED: Select<'static> = Select {
    id: "licensed",
    label: "Ліцензія",
    options: &[
        ("Всі", ""),
        ("Тільки ліцензовані", "true"),
        ("Без ліцензії", "false"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        TYPE.definition(),
        STATUS.definition(),
        TRANSLATION_STATUS.definition(),
        LICENSED.definition(),
        FilterDef::Text {
            id: "genres".into(),
            label: "Жанри через кому".into(),
        },
        FilterDef::Text {
            id: "tags".into(),
            label: "Теги через кому".into(),
        },
        FilterDef::Text {
            id: "hidden".into(),
            label: "Приховані жанри через кому".into(),
        },
    ]
}

const GENRES: &[(&str, &str)] = &[
    ("Антиутопія", "Антиутопія"),
    ("Антологія", "Антологія"),
    ("Апокаліпсис", "Апокаліпсис"),
    ("Бойовик", "Бойовик"),
    ("Бойові мистецтва", "Бойові мистецтва"),
    ("Виживання", "Виживання"),
    ("Гарем", "Гарем"),
    ("Дарк романтика", "Дарк романтика"),
    ("Детектив", "Детектив"),
    ("Джьосей", "Джьосей"),
    ("Для дітей", "Для дітей"),
    ("Доджінші", "Доджінші"),
    ("Драма", "Драма"),
    ("Еротика", "Еротика"),
    ("Еччі", "Еччі"),
    ("Жахи", "Жахи"),
    ("Жорстокість", "Жорстокість"),
    ("Зворотній гарем", "Зворотній гарем"),
    ("Зміна статі", "Зміна статі"),
    ("Ігри", "Ігри"),
    ("Ісекай", "Ісекай"),
    ("Історичний сеттинг", "Історичний сеттинг"),
    ("Іяшікей", "Іяшікей"),
    ("Йонкома", "Йонкома"),
    ("Кодомомуке", "Кодомомуке"),
    ("Комедія", "Комедія"),
    ("Космос", "Космос"),
    ("Махо-шьоджьо", "Махо-шьоджьо"),
    ("Махо-шьонен", "Махо-шьонен"),
    ("Меха", "Меха"),
    ("Містика", "Містика"),
    ("Надприродне", "Надприродне"),
    ("Наукова фантастика", "Наукова фантастика"),
    ("Омегаверс", "Омегаверс"),
    ("Пародія", "Пародія"),
    ("Повсякденність", "Повсякденність"),
    ("Постапокаліптика", "Постапокаліптика"),
    ("Пригоди", "Пригоди"),
    ("Психологія", "Психологія"),
    ("Романтика", "Романтика"),
    ("Сейнен", "Сейнен"),
    ("Сентай", "Сентай"),
    ("Сентай", "Сентай"),
    ("Трагедія", "Трагедія"),
    ("Трилер", "Трилер"),
    ("Університет", "Університет"),
    ("Утопія", "Утопія"),
    ("Фантастика", "Фантастика"),
    ("Фентезі", "Фентезі"),
    ("Філософія", "Філософія"),
    ("Школа", "Школа"),
    ("Шьоджьо", "Шьоджьо"),
    ("Шьоджьо-ай", "Шьоджьо-ай"),
    ("Шьонен", "Шьонен"),
    ("Шьонен-ай", "Шьонен-ай"),
    ("Юрі", "Юрі"),
    ("Яой", "Яой"),
];

const TAGS: &[(&str, &str)] = &[
    ("Адаптація", "Адаптація"),
    ("Академія", "Академія"),
    ("Ангст", "Ангст"),
    ("Аристократія", "Аристократія"),
    ("Артефакти", "Артефакти"),
    ("Бара", "Бара"),
    ("БДСМ", "БДСМ"),
    ("Божевілля", "Божевілля"),
    ("Бої", "Бої"),
    ("Бої на мечах", "Бої на мечах"),
    ("Вампіри", "Вампіри"),
    ("Відео-ігри", "Відео-ігри"),
    ("Війна", "Війна"),
    ("Віртуальна реальність", "Віртуальна реальність"),
    ("Втрата пам'яті", "Втрата пам'яті"),
    ("Вуличні бої", "Вуличні бої"),
    ("Габаритний актив", "Габаритний актив"),
    ("Габаритний пасив", "Габаритний пасив"),
    ("ГГ жінка", "ГГ жінка"),
    ("ГГ чоловік", "ГГ чоловік"),
    ("Гендерна інтрига", "Гендерна інтрига"),
    ("Ґідверс", "Ґідверс"),
    ("Гільдії", "Гільдії"),
    ("Ґяру", "Ґяру"),
    ("Демони", "Демони"),
    ("Діти", "Діти"),
    ("Дорослі стосунки", "Дорослі стосунки"),
    ("Дружба", "Дружба"),
    ("Друзі дитинства", "Друзі дитинства"),
    ("Епізод життя", "Епізод життя"),
    ("Еспери", "Еспери"),
    ("Звірі", "Звірі"),
    ("Звіролюди", "Звіролюди"),
    ("Злочини", "Злочини"),
    ("Знущання", "Знущання"),
    ("Зомбі", "Зомбі"),
    ("Зрада", "Зрада"),
    ("Кінки", "Кінки"),
    ("Кохання", "Кохання"),
    ("Культивація", "Культивація"),
    ("Куховарення", "Куховарення"),
    ("Лиходії", "Лиходії"),
    ("Любовний квадрат", "Любовний квадрат"),
    ("Любовний трикутник", "Любовний трикутник"),
    ("Магія", "Магія"),
    ("Медицина", "Медицина"),
    ("Мистецтво", "Мистецтво"),
    ("Міфічні істоти", "Міфічні істоти"),
    ("Молодший актив", "Молодший актив"),
    ("Молодший пасив", "Молодший пасив"),
    ("Музика", "Музика"),
    ("Насилля", "Насилля"),
    ("Непорозуміння", "Непорозуміння"),
    ("Нерозділене кохання", "Нерозділене кохання"),
    ("Нінджя", "Нінджя"),
    ("Обмін тілами", "Обмін тілами"),
    ("Одержимість", "Одержимість"),
    ("Офісні працівники", "Офісні працівники"),
    ("Парапсихологія", "Парапсихологія"),
    ("Перше кохання", "Перше кохання"),
    ("Підземелля", "Підземелля"),
    ("Підняття вежею", "Підняття вежею"),
    ("Політика", "Політика"),
    ("Поліція", "Поліція"),
    ("Прибульці", "Прибульці"),
    ("Привиди", "Привиди"),
    ("Провідники", "Провідники"),
    ("Регресія", "Регресія"),
    ("Реінкарнація", "Реінкарнація"),
    ("Ретро", "Ретро"),
    ("Різниця у віці", "Різниця у віці"),
    ("Саб-дом", "Саб-дом"),
    ("Садизм-мазохізм", "Садизм-мазохізм"),
    ("Самураї", "Самураї"),
    ("Система", "Система"),
    ("Старший актив", "Старший актив"),
    ("Старший пасив", "Старший пасив"),
    ("Стрибок у часі", "Стрибок у часі"),
    ("Суперсили", "Суперсили"),
    ("Сучасність", "Сучасність"),
    ("Тентаклі", "Тентаклі"),
    ("Трансгендери", "Трансгендери"),
    ("Фетишизм", "Фетишизм"),
    ("Цундере", "Цундере"),
    ("Чарівники", "Чарівники"),
    ("Чудовиська", "Чудовиська"),
    ("Шоубіз", "Шоубіз"),
    ("Якудзи", "Якудзи"),
    ("Янголи", "Янголи"),
    ("Яндере", "Яндере"),
];

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "title/")
}

fn selected(filters: &[FilterValue], id: &str) -> ResultOf<Vec<&'static str>> {
    let choices = if id == "tags" { TAGS } else { GENRES };
    filter_text(filters, id)
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            choices
                .iter()
                .find(|(label, key)| *label == s || *key == s)
                .map(|(_, value)| *value)
                .ok_or_else(|| UNSUPPORTED.into())
        })
        .collect()
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/title/")) {
        let path = format!("title/{}", raw.split(['/', '?', '#']).next().ok_or(BAD)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    if q.chars().count() == 1 {
        return Err(UNSUPPORTED.into());
    }
    let mut url = format!("{SITE}/api/titles?page={n}&limit=28");
    if mode == "search" {
        let sort = SORT.selected(filters)?.unwrap_or("rating");
        url.push_str(&format!("&q={}&sort={sort}", encode(q)));
        for id in ["genres", "tags"] {
            let values = selected(filters, id)?;
            if !values.is_empty() {
                url.push_str(&format!("&{id}={}", encode(&values.join(","))));
            }
        }
        for (key, value) in [
            ("type", TYPE.selected(filters)?),
            ("status", STATUS.selected(filters)?),
            ("translation_status", TRANSLATION_STATUS.selected(filters)?),
            ("isLicensed", LICENSED.selected(filters)?),
        ] {
            if let Some(item) = value.filter(|s| !s.is_empty()) {
                url.push_str(&format!("&{key}={}", encode(item)));
            }
        }
    } else {
        if LICENSED.selected(filters)? == Some("false") {
            url.push_str("&isLicensed=false");
        }
        url.push_str(if mode == "latest" {
            "&sort=updated"
        } else {
            "&sort=popular"
        });
    }
    let hidden = selected(filters, "hidden")?;
    let result = xhr_json(&url)?;
    let mut books = vec![];
    for row in array(&result["titles"])? {
        if row["type"] == "novel"
            || row["genres"].as_array().is_some_and(|genres| {
                genres
                    .iter()
                    .any(|v| v.as_str().is_some_and(|s| hidden.contains(&s)))
            })
        {
            continue;
        }
        let path = format!("title/{}", required(&row["_id"])?);
        validate(&path)?;
        books.push(book(
            &path,
            required(&row["title"])?,
            row["cover"].as_str(),
        )?);
    }
    let has_next_page =
        result["totalPages"].as_u64().ok_or(BAD)? > result["page"].as_u64().ok_or(BAD)?;
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn slug(path: &str) -> ResultOf<&str> {
    path.strip_prefix("title/").ok_or_else(|| DENIED.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let id = slug(path)?;
    let row = xhr_json(&format!("{SITE}/api/titles/{id}"))?;
    if row["_id"] != id || row["type"] == "novel" {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    genres.extend(row["ageRating"].as_str().map(str::to_owned));
    genres.extend(row["type"].as_str().map(str::to_owned));
    let mut lines = vec![];
    lines.extend(row["description"].as_str().map(str::to_owned));
    let mut authors = vec![];
    for key in [
        "genres",
        "tags",
        "alternativeTitles",
        "authorRef",
        "illustratorRef",
    ] {
        if row[key].is_null() {
            continue;
        }
        for v in array(&row[key])? {
            match key {
                "alternativeTitles" => lines.push(required(v)?.into()),
                "authorRef" | "illustratorRef" => {
                    authors.extend(v["name"].as_str().map(str::to_owned))
                }
                _ => genres.push(required(v)?.into()),
            }
        }
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        status: row["translation_status"].as_str().map(str::to_owned),
        cover_url: cover(row["cover"].as_str()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut chapters = vec![];
    let mut publication = Publication::default();
    let mut dates = vec![];
    if n == 1 {
        let data = xhr_json(&format!("{SITE}/api/chapters/title/{}", slug(path)?))?;
        for item in array(&data)? {
            let id = required(&item["_id"])?;
            work_path(id, "")?;
            let volume = item["volumeNumber"].as_i64().ok_or(BAD)?;
            let number = item["chapterNumber"].as_f64().ok_or(BAD)?;
            let name = item["chapterName"].as_str().unwrap_or_default();
            let label = format!("Том {volume} Розділ {number} {name}");
            let item_chapter = chapter(path, id, &label, Some(number as f32))?;
            let teams = item["teams"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|team| team["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ");
            publication.credit(&item_chapter, Some(&teams));
            dates.push(
                item["createdAt"]
                    .as_str()
                    .or_else(|| item["updatedAt"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
            );
            chapters.push(item_chapter);
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    work_path(id, "")?;
    let data = xhr_json(&format!("{SITE}/api/chapters/{id}"))?;
    let urls = array(&data["pages"])?
        .iter()
        .map(|v| image(SITE, required(v)?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
