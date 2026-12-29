use crate::reader::*;
use omnira_source_sdk::templates::catalog::Select;

pub(crate) const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sıralama",
    options: &[
        ("Son Güncellenen", "latest"),
        ("En Popüler", "popular"),
        ("En Yüksek Puan", "rating"),
        ("A-Z", "title"),
    ],
};
pub(crate) const TYPE: Select<'static> = Select {
    id: "type",
    label: "Tür",
    options: &[
        ("Tümü", ""),
        ("Manga", "manga"),
        ("Manhwa", "manhwa"),
        ("Manhua", "manhua"),
        ("Çizgi Roman", "comic"),
    ],
};
pub(crate) const STATUS: Select<'static> = Select {
    id: "status",
    label: "Durum",
    options: &[
        ("Tümü", ""),
        ("Devam Ediyor", "ongoing"),
        ("Tamamlandı", "completed"),
        ("Ara Verildi", "hiatus"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        SORT.definition(),
        TYPE.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Kategoriler (virgülle ayırın)".into(),
        },
    ]
}

pub(crate) const GENRES: &[(&str, &str, &str)] = &[
    ("Aksiyon", "Action", ""),
    ("Macera", "Adventure", ""),
    ("Komedi", "Comedy", ""),
    ("Drama", "Drama", ""),
    ("Fantastik", "Fantasy", ""),
    ("Tarihi", "Historical", ""),
    ("Korku", "Horror", ""),
    ("Isekai", "Isekai", ""),
    ("Dövüş Sanatları", "Martial Arts", ""),
    ("Gizem", "Mystery", ""),
    ("Reenkarnasyon", "Reincarnation", ""),
    ("Romantik", "Romance", ""),
    ("Okul", "School", ""),
    ("Bilim Kurgu", "Sci-Fi", ""),
    ("Doğaüstü", "Supernatural", ""),
    ("Gerilim", "Thriller", ""),
    ("Ecchi", "Ecchi", ""),
    ("Harem", "Harem", ""),
    ("Josei", "Josei", ""),
    ("Yetişkin", "Mature", ""),
    ("Mecha", "Mecha", ""),
    ("Psikolojik", "Psychological", ""),
    ("Seinen", "Seinen", ""),
    ("Shoujo", "Shoujo", ""),
    ("Shounen", "Shounen", ""),
    ("Günlük Yaşam", "Slice of Life", ""),
    ("Spor", "Sports", ""),
    ("Trajedi", "Tragedy", ""),
    ("Webtoon", "Webtoon", ""),
    ("Manhwa", "Manhwa", ""),
    ("Manhua", "Manhua", ""),
];

pub use crate::series::{catalog, chapters, details, images, validate};
