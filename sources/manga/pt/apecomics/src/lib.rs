// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/pt/apecomics and lib-multisrc/mangawork.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.pt.apecomics";
const NAME: &str = "Capitoons";
const LANG: &str = "pt-BR";
const SITE: &str = "https://capitoons.com";
const BASE: &str = "https://capitoons.com";
const SLUG: &str = "apecomics";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Capitoons · pt-BR · manga";
const MATURE: bool = false;
const LATEST: bool = true;
const DIRECTORY: &str = "series";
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
            ("Artes Marciais", "artes-marciais"),
            ("Cultivo", "cultivo"),
            ("Ecchi", "ecchi"),
            ("Fantasia", "fantasia"),
            ("Harem", "harem"),
            ("Jianghu", "jianghu"),
        ],
    ),
    ("years[]", "year", &[("All", ""), ("2026", "2026")]),
];

#[path = "../../../../../templates/mihon_mangawork/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
