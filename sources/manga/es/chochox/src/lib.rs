//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/chochox and lib-multisrc/vercomics (Apache-2.0).
const SITE: &str = "https://chochox.com";
const ORIGINS: &[&str] = &["https://chochox.com"];
const LANGUAGE: &str = "es";
const NAME: &str = "ChoChoX";
const ID: &str = "org.omnira.es.chochox";
const KIND: &str = "manga";
const DESCRIPTION: &str = "ChoChoX · es manga";
const MATURE: bool = true;
const LATEST: bool = false;
const GROUPED: bool = false;
const GENRES_0: &[(&str, &str)] = &[
    ("Ver todos", ""),
    ("Anal", "anal-xxx-comics"),
    ("Comics Porno 3D", "comics-3d"),
    ("Culonas", "culonas-comicsporno-xxx"),
    ("Dragon Ball", "dragon-ball-porno"),
    ("Full Color", "full-color"),
    ("Furry Hentai", "furry-hentai-comics"),
    ("Futanari", "futanari-comics"),
    ("Hinata XXX", "hinata-xxx"),
    ("Lesbianas", "lesbianas"),
    ("Mamadas", "mamadas-comics-porno"),
    ("Milfs", "milfs-porno-comics"),
    ("My Hero Academia XXX", "my-hero-academia-xxx"),
    ("Naruto Hentai XXX", "naruto-hentai-xxx"),
    ("Parodia Porno", "parodia-porno"),
    ("Parodias Porno", "parodias-porno-comics-porno"),
    ("Series TV Porno", "series-tv-xxx-comics-porno"),
    ("Sonic", "sonic"),
    ("Steven Universe", "steven-universe-xxx"),
    ("Tetonas", "tetonas-comics"),
    ("Vaginal", "vaginal-comics-porno"),
];
const GENRES_1: &[(&str, &str)] = &[
    ("Ver todos", ""),
    ("Anal", "anal-xxx-comics"),
    ("Comics Porno 3D", "comics-3d"),
    ("Culonas", "culonas-comicsporno-xxx"),
    ("Dragon Ball", "dragon-ball-porno"),
    ("Full Color", "full-color"),
    ("Furry Hentai", "furry-hentai-comics"),
    ("Futanari", "futanari-comics"),
    ("Hinata XXX", "hinata-xxx"),
    ("Lesbianas", "lesbianas"),
    ("Mamadas", "mamadas-comics-porno"),
    ("Milfs", "milfs-porno-comics"),
    ("My Hero Academia XXX", "my-hero-academia-xxx"),
    ("Naruto Hentai XXX", "naruto-hentai-xxx"),
    ("Parodia Porno", "parodia-porno"),
    ("Parodias Porno", "parodias-porno-comics-porno"),
    ("Series TV Porno", "series-tv-xxx-comics-porno"),
    ("Sonic", "sonic"),
    ("Steven Universe", "steven-universe-xxx"),
    ("Tetonas", "tetonas-comics"),
    ("Vaginal", "vaginal-comics-porno"),
];

#[path = "../../../../../templates/mihon_vercomics/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
