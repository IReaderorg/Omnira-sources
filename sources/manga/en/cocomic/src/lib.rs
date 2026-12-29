//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/cocomic (Cocomic.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.cocomic",
        name: "Cocomic",
        language: "en",
        origin: "https://cocomic.co",
        base: "https://cocomic.co",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            title: "h1.asura-series-title",
            status: ".asura-badge-status",
            author: ".asura-chip-author .author-name-text",
            artist: "",
            summary: ".asura-synopsis-content",
            cover: "img.asura-poster-img",
            genres: "a.asura-genre-tag",
            chapters: "li.wp-manga-chapter:not(.premium)",
            pages: "div.asura-stream-images img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
