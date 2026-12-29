// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readsololevelingmangamanhwaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readsololevelingmangamanhwaonline";
const NAME: &str = "Read Solo Leveling Manga Manhwa Online";
const LANG: &str = "en";
const SITE: &str = "https://ww5.readsololeveling.org";
const BASE: &str = "https://ww5.readsololeveling.org";
const SLUG: &str = "readsololevelingmangamanhwaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manhwa";
const DESCRIPTION: &str = "Read Solo Leveling Manga Manhwa Online · en · manhwa";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    (
        "Solo Leveling Manhwa",
        "/series/SLorg72dcac4836cc453fb76/solo-leveling",
    ),
    (
        "Solo Leveling Light Novel",
        "/series/zKg8ulFDA2yxKstH3RGsWEOb/solo-leveling-light-novel",
    ),
    (
        "Solo Leveling : Ragnarok",
        "/series/SLorg4bc753da1b92d602b39/solo-leveling-ragnarok",
    ),
    (
        "SL: Ragnarok Novel",
        "/series/OnSYBIWKqQkHjInP8nUAwuy6/solo-leveling-ragnarok-novel",
    ),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
