//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/aquamanga (AquaManga.kt, Filters.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.aquamanga",
        name: "Aqua Manga",
        language: "en",
        origin: "https://aquamanga.io",
        base: "https://aquamanga.io",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            route: "aquamanga",
            search_param: "search",
            rows: ".aqua-manga-card",
            link: ".aqua-manga-card__title a",
            next: "a.next",
            title: ".aqua-series-info__title",
            status: ".aqua-sp-status",
            author: ".aqua-sp-fact a[href*='/manga-author/']",
            artist: ".aqua-sp-fact a[href*='/manga-artist/']",
            summary: ".aqua-series-synopsis",
            cover: ".aqua-series-cover__img",
            genres: ".aqua-series-genre-pill",
            chapters: ".aqua-ch-item",
            chapter_link: "a",
            chapter_title: ".aqua-ch-item__name",
            chapter_date: ".aqua-ch-item__time",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
