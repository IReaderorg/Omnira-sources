//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/paradisebl (ParadiseBL.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.paradisebl",
        name: "Paradise BL",
        language: "ar",
        origin: "https://paradise-bl.com",
        base: "https://paradise-bl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            rows: "article.mn-card",
            link: ".mn-card__title a",
            next: ".mn-pagination .next",
            title: ".mn-hero__title",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
