//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/vi/quadaocute (QuaDaoCute.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.vi.quadaocute",
        name: "QuaDaoCute",
        language: "vi",
        origin: "https://qadcuteo.cc",
        base: "https://qadcuteo.cc",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "manga",
            genre: "manga-genre",
            manga_only: false,
            rows: ".page-item-detail",
            title: "div.post-title h1, div.post-title h3, #manga-title > h1",
            status: "",
            author: "",
            artist: "",
            summary: ".summary_content .manga-excerpt, .description-summary",
            cover: ".summary_image img",
            genres: ".genres-content a",
            tags: ".tags-content a",
            chapter_link: "li > a",
            chapter_date: ".chapter-release-date a[title], .chapter-release-date",
            pages: ".reading-content .text-left:not(:has(.blocks-gallery-item)) img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
