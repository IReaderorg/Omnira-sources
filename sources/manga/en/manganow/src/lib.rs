// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/manganow and lib-multisrc/mangareader.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.manganow";
const NAME: &str = "MangaNow";
const LANG: &str = "en";
const SITE: &str = "https://manganow.to";
const BASE: &str = "https://manganow.to";
const SLUG: &str = "manganow";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaNow · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;
const OPTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "sort",
        &[
            ("default", "default"),
            ("latest-updated", "latest-updated"),
            ("score", "score"),
            ("name-az", "name-az"),
            ("release-date", "release-date"),
            ("most-viewed", "most-viewed"),
        ],
    ),
    (
        "type",
        &[
            ("All", ""),
            ("Manga", "8"),
            ("Manhua", "53"),
            ("Manhwa", "39"),
            ("OEL", "169"),
            ("Web Comic", "344"),
            ("Webtoon", "983"),
        ],
    ),
    (
        "status",
        &[
            ("All", ""),
            ("Completed", "completed"),
            ("Ongoing", "ongoing"),
            ("On-hiatus", "on-hiatus"),
            ("Discontinued", "discontinued"),
            ("Not-yet-published", "not-yet-published"),
        ],
    ),
    (
        "score",
        &[
            ("All", ""),
            ("(1) Appalling", "1"),
            ("(2) Horrible", "2"),
            ("(3) Very Bad", "3"),
            ("(4) Bad", "4"),
            ("(5) Average", "5"),
            ("(6) Fine", "6"),
            ("(7) Good", "7"),
            ("(8) Very Good", "8"),
            ("(9) Great", "9"),
            ("(10) Masterpiece", "10"),
        ],
    ),
    (
        "genres",
        &[
            ("All", ""),
            ("Action", "1"),
            ("Adventure", "2"),
            ("Animated", "641"),
            ("Anime", "375"),
            ("Cartoon", "463"),
            ("Comedy", "3"),
            ("Comic", "200"),
            ("Completed", "326"),
            ("Cooking", "133"),
            ("Detective", "386"),
            ("Doujinshi", "534"),
            ("Drama", "10"),
            ("Ecchi", "41"),
            ("Fantasy", "17"),
            ("Gender Bender", "89"),
            ("Harem", "11"),
            ("Historical", "30"),
            ("Horror", "21"),
            ("Isekai", "70"),
            ("Josei", "67"),
            ("Magic", "420"),
            ("Manga", "137"),
            ("Manhua", "51"),
            ("Manhwa", "79"),
            ("Martial Arts", "12"),
            ("Mature", "22"),
            ("Mecha", "72"),
            ("Military", "1180"),
            ("Mystery", "44"),
            ("One shot", "721"),
            ("Psychological", "23"),
            ("Reincarnation", "1603"),
            ("Romance", "13"),
            ("School Life", "4"),
            ("Sci-fi", "24"),
            ("Seinen", "25"),
            ("Shoujo", "33"),
            ("Shoujo Ai", "123"),
            ("Shounen", "5"),
            ("Shounen Ai", "680"),
            ("Slice of Life", "14"),
            ("Smut", "734"),
            ("Sports", "142"),
            ("Super Power", "28"),
            ("Supernatural", "6"),
            ("Thriller", "1816"),
            ("Tragedy", "97"),
            ("Webtoon", "60"),
        ],
    ),
];

#[path = "../../../../../templates/mihon_mangareader/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
