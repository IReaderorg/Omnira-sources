//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/manhwatoon (ManhwaToon.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.manhwatoon",
        name: "Manhwa Toon",
        language: "en",
        origin: "https://www.manhwatoon.com",
        base: "https://www.manhwatoon.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "manhwa",
            genre: "manhwa-genre",
            rows: "article.ember-card",
            link: "h3 a",
            title: ".mt-detail-info h1",
            status: "",
            author: ".mt-creators a[href*='/manhwa-author/']",
            artist: ".mt-creators a[href*='/manhwa-artist/']",
            cover: ".mt-detail-cover img",
            genres: ".mt-detail-genres a",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
