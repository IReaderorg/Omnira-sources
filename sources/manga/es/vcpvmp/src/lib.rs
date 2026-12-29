//! Rust adaptation of Keiyoushi extensions-source@79b9d048914d49008d943dbc4aacd8e6dea07af5 src/es/vcpvmp and lib-multisrc/vercomics (Apache-2.0).
const SITE: &str = "https://vercomicsporno.com";
const ORIGINS: &[&str] = &["https://vercomicsporno.com", "https://vermangasporno.com"];
const LANGUAGE: &str = "es";
const NAME: &str = "VCPVMP";
const ID: &str = "org.omnira.es.vcpvmp";
const KIND: &str = "manga";
const DESCRIPTION: &str = "VCPVMP · es manga";
const MATURE: bool = true;
const LATEST: bool = false;
const GROUPED: bool = true;
const GENRES_0: &[(&str, &str)] = &[
    ("Ver todos", ""),
    ("Anal", "anal"),
    ("Big Ass", "big-ass-xxx"),
    ("Big Breasts", "big-breasts-xxx"),
    ("Big Cock", "big-cock"),
    ("Big Penis", "big-penis"),
    ("Big Tits", "big-tits"),
    ("Blowjob", "blowjob"),
    ("Culonas", "culonas-xxx"),
    ("Cum", "cum"),
    ("Dark Skin", "dark-skin"),
    ("Furry", "furry-xxx"),
    ("Hot Girls", "hot-girls-xxx"),
    ("Incest", "incest"),
    ("Mamadas", "mamadas"),
    ("Muscle", "muscle"),
    ("Nakadashi", "nakadashi-xxx"),
    ("Sole Female", "sole-female-xxx"),
    ("Sole Male", "sole-male"),
    ("Tetonas", "tetonas-xxx"),
];
const GENRES_1: &[(&str, &str)] = &[
    ("Ver todos", ""),
    ("Ahegao", "ahegao-xxx"),
    ("Anal", "anal"),
    ("Big Ass", "big-ass-xxx"),
    ("Big Breasts", "big-breasts-xxx"),
    ("Big Penis", "big-penis-xxx"),
    ("BlowJob", "blowjob-xxx"),
    ("Creampie", "creampie-xxx"),
    ("Cum", "cum-xxx"),
    ("Hairy", "hairy-xxx"),
    ("Incest", "incest"),
    ("Manga Hentai", "xxx-manga-hentai"),
    ("Milf", "milfs-xxx-xxx"),
    ("Mosaic Censorship", "mosaic-censorship-xxx"),
    ("Nakadashi", "nakadashi-xxx"),
    ("Paizuri", "paizuri"),
    ("Schoolgirl Uniform", "schoolgirl-uniform"),
    ("Sin Censura", "sin-censura-xxx"),
    ("Squirting", "squirting-xxx"),
    ("Student", "student-xxx"),
    ("Unusual Pupils", "unusual-pupils-xxx"),
];

#[path = "../../../../../templates/mihon_vercomics/provider.rs"]
mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

omnira_source_sdk::export_extended_source!(reader::Reader);
