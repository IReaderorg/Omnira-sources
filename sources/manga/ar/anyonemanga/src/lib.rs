//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/ar/anyonemanga (AnyoneManga.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.ar.anyonemanga",
        name: "Anyone Manga",
        language: "ar",
        origin: "https://anyonemanga.com",
        base: "https://anyonemanga.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            mode: ChapterMode::MangaAjax,
            rows: ".am-manga-card",
            search_rows: ".am-manga-card",
            link: ".am-manga-card__title a",
            title: ".am-manga-hero__title",
            status: "",
            author: "",
            artist: "",
            summary: ".am-manga-summary__text",
            cover: ".am-manga-hero__cover img",
            genres: ".am-genres-wrap a",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
