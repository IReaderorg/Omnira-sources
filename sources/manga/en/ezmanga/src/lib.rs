//! Rust adaptation of src/en/ezmanga and lib-multisrc/ezmanhwa. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.ezmanga",
    name: "EZmanga",
    lang: "en",
    origins: &["https://ezmanga.org", "https://vapi.ezmanga.org"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Illustrated series and free chapters from ezmanga.org.",
};

#[derive(Default)]
struct Provider;

impl mihon_ezmanhwa::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const GENRES: &'static [(&'static str, &'static str)] = &[
        ("All", ""),
        ("Isekai", "isekai"),
        ("Action", "action"),
        ("Adventure", "adventure"),
        ("All Ages", "all-ages"),
        ("Comedy", "comedy"),
        ("Drama", "drama"),
        ("Fantasy", "fantasy"),
        ("GORE", "gore"),
        ("Game World", "game-world"),
        ("Gender Bender", "gender-bender"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Josei", "josei"),
        ("Magic", "magic"),
        ("Martial Arts", "martial-arts"),
        ("Modern", "modern"),
        ("Mystery", "mystery"),
        ("Psychological", "psychological"),
        ("Regression", "regression"),
        ("Romance", "romance"),
        ("Royalty", "royalty"),
        ("School Life", "school-life"),
        ("Science Fiction", "science-fiction"),
        ("Slice of Life", "slice-of-life"),
        ("Sports", "sports"),
        ("Supernatural", "supernatural"),
        ("Thriller", "thriller"),
        ("Webtoon", "webtoon"),
        ("Another World", "another-world"),
        ("Crossdressing", "crossdressing"),
        ("Dr", "dr"),
        ("Elf", "elf"),
        ("Female Cartoon", "emale-cartoon"),
        ("Full Color", "full-color"),
        ("Love Affair", "love-affair"),
        ("Manhwa", "manhwa"),
        ("Pure", "pure"),
        ("Revenge", "revenge"),
        ("Shoujo", "shoujo"),
        ("White Cat", "white-cat"),
    ];
}

type Extension = Guest<mihon_ezmanhwa::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
