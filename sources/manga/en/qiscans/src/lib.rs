//! Rust adaptation of src/en/qiscans and lib-multisrc/ezmanhwa. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.qiscans",
    name: "QiScans",
    lang: "en",
    origins: &["https://qimanga.com", "https://api.qimanga.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Illustrated series and free chapters from qimanga.com.",
};

#[derive(Default)]
struct Provider;

impl mihon_ezmanhwa::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const GENRES: &'static [(&'static str, &'static str)] = &[
        ("All", ""),
        ("Acting", "acting"),
        ("Action", "action"),
        ("Action (Alt)", "action-582"),
        ("Adventure", "adventure"),
        ("Adventure (Alt)", "adventure-589"),
        ("Apocalypse", "apocalypce"),
        ("Comedy", "comedy"),
        ("Cooking", "cooking"),
        ("Crazy MC", "crazy-mc"),
        ("Cultivation", "cultivation"),
        ("Drama", "drama"),
        ("Ecchi", "ecchi"),
        ("Fantasy", "fantasy"),
        ("Fantasy (Alt)", "fantasy-747"),
        ("Fight", "fight"),
        ("Gender Bender", "gender-bender"),
        ("Harem", "harem"),
        ("Hidden", "hidden"),
        ("Historical", "historical"),
        ("Horror", "horror"),
        ("Josei", "josei"),
        ("Live", "live"),
        ("Magic", "magic"),
        ("Manhua", "manhua"),
        ("Martial Arts", "martial-arts"),
        ("Mature", "mature"),
        ("Mecha", "mecha"),
        ("Medieval Area", "medieval-area"),
        ("Munchkin", "munchkin"),
        ("Murim", "murim"),
        ("Mystery", "mystery"),
        ("Myth", "myth"),
        ("Politics", "politics"),
        ("Psychological", "psychological"),
        ("Reincarnation", "reincarnation"),
        ("Revenge", "revenge"),
        ("Romance", "romance"),
        ("School Life", "school-life"),
        ("Sci-Fi", "sci-fi"),
        ("Seinen", "seinen"),
        ("Shounen", "shounen"),
        ("Slice of Life", "slice-of-life"),
        ("Sports", "sports"),
        ("Supernatural", "supernatural"),
        ("Superpower", "superpower"),
        ("System", "system"),
        ("Taming", "taming"),
        ("Tower", "tower"),
        ("Tragedy", "tragedy"),
        ("Urban", "urban"),
        ("Vampires", "vampiers"),
        ("Virtual Reality", "virtual-reality"),
        ("Wuxia", "wuxia"),
    ];
}

type Extension = Guest<mihon_ezmanhwa::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
