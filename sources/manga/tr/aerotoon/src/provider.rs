use crate::reader::*;
use omnira_source_sdk::templates::catalog::Select;

pub(crate) const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sıralama",
    options: &[
        ("En Popüler", "popular"),
        ("Son Güncellenen", "latest"),
        ("En Yüksek Puan", "rating"),
        ("A-Z", "title"),
    ],
};
pub(crate) const TYPE: Select<'static> = Select {
    id: "type",
    label: "Format",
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
        ("Güncel", "current"),
        ("Tamamlandı", "completed"),
        ("Ara Verildi", "hiatus"),
        ("İptal Edildi", "cancelled"),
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
    ("Aksiyon", "Action", "aksiyon"),
    ("Macera", "Adventure", "macera"),
    ("Komedi", "Comedy", "komedi"),
    ("Drama", "Drama", "drama"),
    ("Fantastik", "Fantasy", "fantastik"),
    ("Tarihi", "Historical", "tarihi"),
    ("Korku", "Horror", "korku"),
    ("Isekai", "Isekai", "isekai"),
    ("Dövüş Sanatları", "Martial Arts", "dovus-sanatlari"),
    ("Gizem", "Mystery", "gizem"),
    ("Reenkarnasyon", "Reincarnation", "reenkarnasyon"),
    ("Romantik", "Romance", "romantik"),
    ("Okul", "School", "okul"),
    ("Bilim Kurgu", "Sci-Fi", "bilim-kurgu"),
    ("Doğaüstü", "Supernatural", "dogaustu"),
    ("Gerilim", "Thriller", "gerilim"),
    ("Ecchi", "Ecchi", "ecchi"),
    ("Harem", "Harem", "harem"),
    ("Josei", "Josei", "josei"),
    ("Yetişkin", "Mature", "yetiskin"),
    ("Mecha", "Mecha", "mecha"),
    ("Psikolojik", "Psychological", "psikolojik"),
    ("Seinen", "Seinen", "seinen"),
    ("Shoujo", "Shoujo", "shoujo"),
    ("Shounen", "Shounen", "shounen"),
    ("Günlük Yaşam", "Slice of Life", "gunluk-yasam"),
    ("Spor", "Sports", "spor"),
    ("Trajedi", "Tragedy", "trajedi"),
    ("Webtoon", "Webtoon", "webtoon"),
    ("Manhwa", "Manhwa", "manhwa"),
    ("Manhua", "Manhua", "manhua"),
];

pub use crate::series::{catalog, chapters, details, images, validate};
