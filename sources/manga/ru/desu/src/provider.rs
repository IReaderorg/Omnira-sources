use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const SORT: Select<'static> = Select {
    id: "sort",
    label: "Сортировка",
    options: &[
        ("По популярности", "popular"),
        ("По обновлению", "updated"),
        ("По алфавиту", "name"),
        ("По добавлению", "id"),
    ],
};
const LANGUAGE: Select<'static> = Select {
    id: "language",
    label: "Название",
    options: &[("Оригинал", "eng"), ("Русское", "rus")],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        LANGUAGE.definition(),
        FilterDef::Text {
            id: "status".into(),
            label: "Статус".into(),
        },
        FilterDef::Text {
            id: "types".into(),
            label: "Тип".into(),
        },
        FilterDef::Text {
            id: "include".into(),
            label: "Жанры и теги +".into(),
        },
        FilterDef::Text {
            id: "exclude".into(),
            label: "Жанры и теги −".into(),
        },
    ]
}

const STATUS: &[(&str, &str)] = &[
    ("Выходит", "ongoing"),
    ("Издано", "released"),
    ("Переводится", "continued"),
    ("Завершено", "completed"),
    ("Без 18+", "no18plus"),
];
const TYPES: &[(&str, &str)] = &[
    ("Манга", "manga"),
    ("Манхва", "manhwa"),
    ("Маньхуа", "manhua"),
    ("Ваншот", "one_shot"),
    ("Комикс", "comics"),
];
const GENRES: &[(&str, &str)] = &[
    ("Безумие", "90-Dementia"),
    ("Боевые искусства", "66-Martial Arts"),
    ("В цвете", "70-Color"),
    ("Вампиры", "64-Vampire"),
    ("Веб", "84-Web"),
    ("Гарем", "71-Harem"),
    ("Героическое фэнтези", "92-Heroic Fantasy"),
    ("Демоны", "72-Demons"),
    ("Детектив", "46-Mystery"),
    ("Дзёсей", "87-Josei"),
    ("Драма", "50-Drama"),
    ("Ёнкома", "95-Yonkoma"),
    ("Игры", "79-Game"),
    ("Исекай", "89-Isekai"),
    ("Исторический", "69-Historical"),
    ("Комедия", "49-Comedy"),
    ("Космос", "85-Space"),
    ("ЛитRPG", "77-LitRPG"),
    ("Магия", "58-Magic"),
    ("Меха", "83-Mecha"),
    ("Мистика", "61-Mystic"),
    ("Музыка", "78-Music"),
    ("Научная фантастика", "96-Sci-Fi"),
    ("Пародия", "86-Parody"),
    ("Повседневность", "54-Slice of Life"),
    ("Постапокалиптика", "93-Post Apocalyptic"),
    ("Приключения", "68-Adventure"),
    ("Психологическое", "67-Psychological"),
    ("Романтика", "62-Romance"),
    ("Самураи", "88-Samurai"),
    ("Сверхъестественное", "48-Supernatural"),
    ("Сёдзе", "63-Shoujo"),
    ("Сейнен", "52-Seinen"),
    ("Сёнен", "47-Shounen"),
    ("Спорт", "76-Sports"),
    ("Супер сила", "82-Super Power"),
    ("Трагедия", "91-Tragedy"),
    ("Триллер", "81-Thriller"),
    ("Ужасы", "80-Horror"),
    ("Фантастика", "53-Fiction"),
    ("Фэнтези", "57-Fantasy"),
    ("Хентай", "59-Hentai"),
    ("Школа", "60-School"),
    ("Экшен", "56-Action"),
    ("Этти", "51-Ecchi"),
    ("Азартные игры", "142-Gambling"),
    ("Алхимия", "143-Alchemy"),
    ("Ангелы", "145-Angels"),
    ("Антигерой", "146-Anti-hero"),
    ("Антиутопия", "147-Dystopia"),
    ("Апокалипсис", "148-Apocalypse"),
    ("Аристократия", "243-Aristocracy"),
    ("Армия", "149-Army"),
    ("Артефакты", "150-Artifacts"),
    ("Боги", "151-Gods"),
    ("Бои на мечах", "152-Sword Fighting"),
    ("Борьба за власть", "153-Power Struggle"),
    ("Брат и сестра", "154-Brother and Sister"),
    ("Будущее", "155-Future"),
    ("Ведьма", "156-Witch"),
    ("Вестерн", "157-Western"),
    ("Видеоигры", "158-Video Games"),
    ("Виртуальная реальность", "159-Virtual Reality"),
    ("Владыка демонов", "160-Demon Lord"),
    ("Военные", "161-Military"),
    ("Война", "162-War"),
    ("Волшебники / маги", "163-Wizards / Mages"),
    ("Волшебные существа", "164-Magical Creatures"),
    (
        "Воспоминания из другого мира",
        "165-Memories from Another World",
    ),
    ("Выживание", "166-Survival"),
    ("ГГ женщина", "167-Female MC"),
    ("ГГ имба", "168-IMBA MC"),
    ("ГГ мужчина", "169-Male MC"),
    ("Геймеры", "170-Gamers"),
    ("Гильдии", "171-Guilds"),
    ("Глупый ГГ", "172-Stupid MC"),
    ("Гоблины", "173-Goblins"),
    ("Горничные", "174-Maids"),
    ("Гяру", "176-Gyaru"),
    ("Драконы", "177-Dragons"),
    ("Дружба", "178-Friendship"),
    ("Жестокий мир", "179-Cruel World"),
    ("Животные компаньоны", "180-Animal Companions"),
    ("Завоевание мира", "181-World Conquest"),
    ("Зверолюди", "182-Beastmen"),
    ("Злые духи", "183-Evil Spirits"),
    ("Зомби", "184-Zombies"),
    ("Игровые элементы", "185-Gaming elements"),
    ("Империи", "186-Empires"),
    ("Квесты", "188-Quests"),
    ("Кулинария", "189-Cooking"),
    ("Культивирование", "190-Cultivation"),
    ("Легендарное оружие", "191-Legendary weapons"),
    ("Магическая академия", "193-Magic academy"),
    ("Мафия", "194-Mafia"),
    ("Медицина", "195-Medicine"),
    ("Месть", "196-Revenge"),
    ("Моли", "192-Moli"),
    ("Монстродевушки", "197-Monster girls"),
    ("Монстры", "198-Monsters"),
    ("Мурим", "199-Murim"),
    ("Навыки / способности", "200-Skills / abilities"),
    ("Наёмники", "201-Mercenaries"),
    ("Насилие / жестокость", "202-Violence / cruelty"),
    ("Нежить", "203-Undead"),
    ("Ниндзя", "204-Ninja"),
    ("Обмен телами", "205-Body swap"),
    ("Обратный Гарем", "206-Reverse Harem"),
    ("Огнестрельное оружие", "207-Firearms"),
    ("Офисные Работники", "208-Office workers"),
    ("Пираты", "209-Pirates"),
    ("Подземелья", "210-Dungeons"),
    ("Политика", "211-Politics"),
    ("Полиция", "212-Police"),
    ("Полноцветный", "214-Full color"),
    ("Путешествие во времени", "217-Time travel"),
    ("Рабы", "218-Slaves"),
    ("Разумные расы", "219-Sentient races"),
    ("Ранги силы", "220-Power ranks"),
    ("Реинкарнация", "221-Reincarnation"),
    ("Роботы", "222-Robots"),
    ("Рыцари", "223-Knights"),
    ("Система", "225-System"),
    ("Скрытие личности", "226-Identity hiding"),
    ("Спасение мира", "227-Saving the world"),
    ("Спортивное тело", "228-Sports body"),
    ("Средневековье", "229-Middle Ages"),
    ("Стимпанк", "230-Steampunk"),
    ("Супергерои", "231-Superheroes"),
    ("Традиционные игры", "232-Traditional games"),
    ("Умный ГГ", "233-Smart GG"),
    ("Учитель", "234-Teacher"),
    ("Философия", "235-Philosophy"),
    ("Хикикомори", "236-Hikikomori"),
    ("Холодное оружие", "237-Cold weapons"),
    ("Шантаж", "238-Blackmail"),
    ("Эльфы", "239-Elves"),
    ("Якудза", "240-Yakuza"),
    ("Яндере", "241-Yandere"),
    ("Япония", "242-Japan"),
];

fn codes(terms: &str, options: &[(&str, &str)]) -> ResultOf<Vec<String>> {
    terms
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|term| {
            options
                .iter()
                .find(|(label, value)| *label == term || *value == term)
                .map(|(_, value)| value.to_string())
                .ok_or_else(|| UNSUPPORTED.into())
        })
        .collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path).map(|_| ())
}

fn id(link: &str) -> ResultOf<&str> {
    let slug = link
        .split(['?', '#'])
        .next()
        .ok_or(BAD)?
        .trim_end_matches('/');
    decimal(slug.rsplit('.').next().ok_or(BAD)?)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/manga/")) {
        return Ok(one_book(details(id(raw.split('/').next().ok_or(BAD)?)?)?));
    }
    let russian = LANGUAGE.selected(filters)? == Some("rus");
    let mut books = vec![];
    if !q.is_empty() {
        let body = format!(
            "q={}&type=manga&_xfToken=&_xfRequestUri=%2Fmanga%2F&_xfNoRedirect=1&_xfResponseType=json",
            encode(q)
        );
        let response = form_query(&format!("{SITE}/manga/search/"), &body)?;
        let doc = Node::parse(response["templateHtml"].as_str().ok_or(BAD)?)?;
        for card in doc.select("li.AniMangaSearchCard")? {
            let Some(link) = attr(&card, "a.AniMangaSearchCard__link", "href")? else {
                continue;
            };
            let Ok(path) = id(&link) else { continue };
            let ru = field(&card, ".AniMangaSearchCard__title")?;
            let original = field(&card, ".AniMangaSearchCard__subtitle")?;
            let name = if russian {
                ru.or(original)
            } else {
                original.or(ru)
            }
            .ok_or(BAD)?;
            let src = attr(&card, "img.AniMangaSearchCard__cover", "src")?
                .map(|s| s.replace("/covers/x120/", "/covers/preview/"));
            books.push(book(path, &name, src.as_deref())?);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut params = vec![];
    if n > 1 {
        params.push(format!("page={n}"));
    }
    for (key, param, options) in [("status", "status", STATUS), ("types", "kinds", TYPES)] {
        let values = codes(filter_text(filters, key), options)?;
        if !values.is_empty() {
            params.push(format!("{param}={}", encode(&values.join(","))));
        }
    }
    let mut genres = codes(filter_text(filters, "include"), GENRES)?;
    for value in codes(filter_text(filters, "exclude"), GENRES)? {
        genres.push(value.replacen('-', "-!", 1));
    }
    if !genres.is_empty() {
        params.push(format!("genres={}", encode(&genres.join(","))));
    }
    let sort = if mode == "latest" {
        "updated"
    } else {
        SORT.selected(filters)?.unwrap_or("popular")
    };
    params.push(format!("order_by={sort}"));
    let doc = document(&format!("{SITE}/manga/?{}", params.join("&")))?;
    for row in doc.select("ol.memberList > li.memberListItem")? {
        let Some(link) = row
            .select_first("h3 a.animeTitle")?
            .or(row.select_first("h3 a")?)
        else {
            continue;
        };
        let href = link.attr("href").ok_or(BAD)?;
        let Ok(path) = id(&href) else { continue };
        let mut title = link.text();
        if russian {
            let suffix = format!(" ({title})");
            title = field(&row, "div.dimmed span")?
                .or_else(|| {
                    link.attr("title")
                        .map(|s| s.trim_end_matches(&suffix).to_string())
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or(title);
        }
        let src = attr(&row, "span.img", "style")?.and_then(|style| {
            Some(
                style
                    .split_once("url(")?
                    .1
                    .split_once(')')?
                    .0
                    .trim_matches(['\'', '"'])
                    .to_owned(),
            )
        });
        books.push(book(path, &title, src.as_deref())?);
    }
    let label = field(&doc, "span.pageNavHeader")?.unwrap_or_else(|| doc.text());
    let more = label.split_once("Страница ").and_then(|(_, tail)| {
        let (a, b) = tail.split_once(" из ")?;
        Some(a.trim().parse::<u32>().ok()? < b.split_whitespace().next()?.parse::<u32>().ok()?)
    });
    let has_next_page =
        more.unwrap_or(doc.select("a")?.iter().any(|a| a.text().contains("Вперёд")));
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = xhr_json(&format!("{SITE}/api/manga//{path}/"))?;
    let row = &data["manga"];
    if row["id"].as_u64().ok_or(BAD)?.to_string() != path {
        return Err(DENIED.into());
    }
    let names = |key: &str| -> Vec<String> {
        row[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v["name"].as_str().map(str::to_owned))
            .collect()
    };
    let authors = names("authors");
    let mut genres = names("genres");
    if let Some(kind) = row["kind"].as_str() {
        let label = TYPES
            .iter()
            .find(|(_, value)| *value == kind)
            .map_or(kind, |entry| entry.0);
        genres.insert(0, label.to_string());
    }
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["name"])
            .or_else(|_| required(&row["russian"]))?
            .into(),
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: row["trans_status"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        genres,
        cover_url: cover(row["cover"]["preview"].as_str()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = xhr_json(&format!("{SITE}/api/manga//{path}/chapters"))?;
    let mut chapters = vec![];
    for row in array(&data["chapters"])? {
        if row["is_readable"] != true {
            continue;
        }
        let id = row["id"].as_u64().ok_or(BAD)?.to_string();
        let number = required(&row["number"])?;
        let mut name = format!(
            "{}. Глава {number}",
            row["volume"].as_str().unwrap_or_default()
        );
        if let Some(title) = row["title"].as_str() {
            name.push(' ');
            name.push_str(title);
        }
        chapters.push(chapter(path, &id, &name, number.parse().ok())?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!("{SITE}/api/manga/{path}/chapters/{id}"))?;
    let urls = array(&data["chapter"]["pages"])?
        .iter()
        .map(|row| image(SITE, required(&row["url"])?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
