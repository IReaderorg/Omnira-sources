//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/sacguzellik (SacGuzellik.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.sacguzellik",
        name: "Saç Güzellik",
        language: "tr",
        origin: "https://www.sacguzellik.com",
        base: "https://www.sacguzellik.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "seri-oku",
            genre: "seri-turleri",
            title: "#mgcr-series-title",
            status: "",
            cover: ".mgcr-modern-card__cover img",
            genres: ".mgcr-modern-card__genres a",
            chapter_link: "a:not(:has(img))",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
