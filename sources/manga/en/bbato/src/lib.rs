// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/bbato at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.bbato";
const NAME: &str = "Bbato";
const LANG: &str = "en";
const SITE: &str = "https://bato1.co.uk";
const BASE: &str = "https://bato1.co.uk";
const SLUG: &str = "bbato";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Bbato · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    [
        "/home",
        "#most-viewed .mt-rank-item",
        ".",
        ".mt-rank-title",
        "img@data-src|src",
        "",
    ],
    [
        "/updated/page/{n}",
        ".mt-updates-grid .mt-card",
        "a.mt-card-cover",
        ".mt-card-title",
        "a.mt-card-cover img@data-src|src",
        ".pagination a[rel=next]",
    ],
    [
        "/filter?keyword={q}{page}",
        ".mt-updates-grid .mt-card",
        "a.mt-card-cover",
        ".mt-card-title",
        "a.mt-card-cover img@data-src|src",
        ".pagination a[rel=next]",
    ],
];
const INFO: [&str; 6] = [
    "h1[itemprop=name]",
    ".mt-comic-poster img@data-src|src",
    ".mt-author-line a",
    "#synopsisModal p, .mt-comic-synopsis p",
    ".mt-status-tag",
    ".mt-comic-badges a, .mt-hero-genres a",
];
const INDEX: [&str; 4] = ["", "", "", ""];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = ".pages .page:not(.notice-page) img";
const ATTRIBUTES: &[&str] = &["data-src", "src"];
type ChoiceSet = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const CHOICES: &[ChoiceSet] = &[
    (
        "type[]",
        "type",
        &[
            ("Manga", "manga"),
            ("One Shot", "one-shot"),
            ("Doujinshi", "doujinshi"),
            ("Novel", "novel"),
            ("Manhwa", "manhwa"),
            ("Manhua", "manhua"),
        ],
    ),
    (
        "genre[]",
        "genre",
        &[
            ("Action", "action"),
            ("Adventure", "adventure"),
            ("Avant Garde", "avant-garde"),
            ("Boys Love", "boys-love"),
            ("Comedy", "comedy"),
            ("Demons", "demons"),
            ("Drama", "drama"),
            ("Ecchi", "ecchi"),
            ("Fantasy", "fantasy"),
            ("Girls Love", "girls-love"),
            ("Gourmet", "gourmet"),
            ("Harem", "harem"),
            ("Horror", "horror"),
            ("Isekai", "isekai"),
            ("Iyashikei", "iyashikei"),
            ("Josei", "josei"),
            ("Kids", "kids"),
            ("Magic", "magic"),
            ("Mahou Shoujo", "mahou-shoujo"),
            ("Martial Arts", "martial-arts"),
            ("Mecha", "mecha"),
            ("Military", "military"),
            ("Music", "music"),
            ("Mystery", "mystery"),
            ("Parody", "parody"),
            ("Psychological", "psychological"),
            ("Reverse Harem", "reverse-harem"),
            ("Romance", "romance"),
            ("School", "school"),
            ("Sci-Fi", "sci-fi"),
            ("Seinen", "seinen"),
            ("Shoujo", "shoujo"),
            ("Shounen", "shounen"),
            ("Slice of Life", "slice-of-life"),
            ("Space", "space"),
            ("Sports", "sports"),
            ("Super Power", "super-power"),
            ("Supernatural", "supernatural"),
            ("Suspense", "suspense"),
            ("Thriller", "thriller"),
            ("Vampire", "vampire"),
        ],
    ),
    (
        "status[]",
        "status",
        &[
            ("Completed", "completed"),
            ("Releasing", "releasing"),
            ("On Hiatus", "on_hiatus"),
            ("Discontinued", "discontinued"),
            ("Not Yet Published", "info"),
        ],
    ),
    (
        "minchap",
        "Length",
        &[
            ("1", "1"),
            ("3", "3"),
            ("5", "5"),
            ("10", "10"),
            ("20", "20"),
            ("30", "30"),
            ("50", "50"),
        ],
    ),
    (
        "sort",
        "Order",
        &[
            ("Recently updated", "recently_updated"),
            ("Recently added", "recently_added"),
            ("Release date", "release_date"),
            ("Name A-Z", "title_az"),
        ],
    ),
];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
