// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/pt/pizzariascan and lib-multisrc/mangawork.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.pt.pizzariascan";
const NAME: &str = "PizzariaScan";
const LANG: &str = "pt-BR";
const SITE: &str = "https://pizzariacomics.com";
const BASE: &str = "https://pizzariacomics.com";
const SLUG: &str = "pizzariascan";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "PizzariaScan · pt-BR · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const DIRECTORY: &str = "todas-as-obras";
type FilterChoice = (&'static str, &'static str);
type FilterOptions = (&'static str, &'static str, &'static [FilterChoice]);
const OPTIONS: &[FilterOptions] = &[
    (
        "order",
        "order",
        &[
            ("A-Z", "title"),
            ("Z-A", "titlereverse"),
            ("Latest Update", "update"),
            ("Latest Added", "latest"),
            ("Popular", "popular"),
        ],
    ),
    (
        "status",
        "status",
        &[
            ("All", ""),
            ("Publishing", "Publishing"),
            ("Finished", "Finished"),
        ],
    ),
    (
        "type",
        "type",
        &[
            ("All", ""),
            ("Manga", "Manga"),
            ("Manhwa", "Manhwa"),
            ("Manhua", "Manhua"),
        ],
    ),
    (
        "genre[]",
        "genre",
        &[
            ("All", ""),
            ("Ação", "acao"),
            ("Action", "action"),
            ("Adaptação", "adaptacao"),
            ("Adaptation", "adaptation"),
            ("Adulto", "adulto"),
            ("Adventure", "adventure"),
            ("Animals", "animals"),
            ("Artes marciais", "artes-marciais"),
            ("ave", "ave"),
            ("Aventura", "aventura"),
            (
                "Aventura Magia Fantasia Adaptação",
                "aventura-magia-fantasia-adaptacao",
            ),
            ("Award Winning", "award-winning"),
            ("Boquete", "boquete"),
            ("Comédia", "comedia"),
            ("Comedy", "comedy"),
            ("Cooking", "cooking"),
            ("Crossdressing", "crossdressing"),
            ("Delinquentes", "delinquentes"),
            ("Delinquents", "delinquents"),
            ("Demônios", "demonios"),
            ("Demons", "demons"),
            ("Drama", "drama"),
            ("Ecchi", "ecchi"),
            ("Erótica", "erotica"),
            ("Erótico", "erotico"),
            ("Esportes", "esportes"),
            ("Fantasia", "fantasia"),
            ("Fantasy", "fantasy"),
            ("Full Color", "full-color"),
            ("Garotas Monstro", "garotas-monstro"),
            ("Genderswap", "genderswap"),
            ("Gore", "gore"),
            ("Gyaru", "gyaru"),
            ("Harem", "harem"),
            ("Incest", "incest"),
            ("Incesto", "incesto"),
            ("Isekai", "isekai"),
            ("Loli", "loli"),
            ("Long Strip", "long-strip"),
            ("Magia", "magia"),
            ("Magic", "magic"),
            ("Manhwa", "manhwa"),
            ("Martial Arts", "martial-arts"),
            ("Masturbação", "masturbacao"),
            ("Mature", "mature"),
            ("Mecha", "mecha"),
            ("Militares", "militares"),
            ("Monster Girls", "monster-girls"),
            ("Monsters", "monsters"),
            ("Monstros", "monstros"),
            ("Ninja", "ninja"),
            ("Office Workers", "office-workers"),
            ("Psychological", "psychological"),
            ("Realidade Virtual", "realidade-virtual"),
            ("Reencarnação", "reencarnacao"),
            ("Reincarnation", "reincarnation"),
            ("Romance", "romance"),
            ("School Life", "school-life"),
            ("Sci-Fi", "sci-fi"),
            ("Seinen", "seinen"),
            ("Sex Toys", "sex-toys"),
            ("Sexual Violence", "sexual-violence"),
            ("Shota", "shota"),
            ("Slice of Life", "slice-of-life"),
            ("Sobrenatural", "sobrenatural"),
            ("Sobrevivência", "sobrevivencia"),
            ("Sugestivo", "sugestivo"),
            ("Supernatural", "supernatural"),
            ("Survival", "survival"),
            ("Thriller", "thriller"),
            ("Time Travel", "time-travel"),
            ("Vida escolar", "vida-escolar"),
            ("Video Games", "video-games"),
            ("Vilã", "vila"),
            ("Villainess", "villainess"),
            ("Violência", "violencia"),
            ("Violência sexual", "violencia-sexual"),
            ("Web Comic", "web-comic"),
            ("Webcomic", "webcomic"),
            ("Webtoon", "webtoon"),
            ("Yuri", "yuri"),
            ("Zombies", "zombies"),
        ],
    ),
    (
        "years[]",
        "year",
        &[
            ("All", ""),
            ("2008", "2008"),
            ("2011", "2011"),
            ("2014", "2014"),
            ("2015", "2015"),
            ("2017", "2017"),
            ("2018", "2018"),
            ("2019", "2019"),
            ("2020", "2020"),
            ("2021", "2021"),
            ("2022", "2022"),
            ("2023", "2023"),
            ("2024", "2024"),
            ("2025", "2025"),
            ("2026", "2026"),
        ],
    ),
];

#[path = "../../../../../templates/mihon_mangawork/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
