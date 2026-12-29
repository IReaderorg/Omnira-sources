//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/merlinmanga (MerlinManga.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.merlinmanga",
        name: "Merlin Manga",
        language: "tr",
        origin: "https://merlinmanga.com",
        base: "https://merlinmanga.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            genre: "genre",
            link: ".mm-card__title a",
            author: "div.author-content > a:not([href$='/merlinmanga/'])",
            artist: "div.artist-content > a:not([href$='/merlinmanga/'])",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
