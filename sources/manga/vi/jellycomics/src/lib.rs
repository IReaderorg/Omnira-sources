//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/vi/jellycomics (JellyComics.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.vi.jellycomics",
        name: "Jelly Comics",
        language: "vi",
        origin: "https://jellycomics.online",
        base: "https://jellycomics.online",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaPage,
            directory: "truyen",
            genre: "the-loai",
            rows: ".comic-list-item",
            link: "a.comic-block-link",
            title: "h2.comic-title",
            status: "",
            cover: ".comic-desc-img",
            genres: "",
            tags: "",
            chapters: "li.wp-manga-chapter, div.chapter-item",
            chapter_title: "p.chapter-title",
            chapter_date: "span.chapter-release-date, p.chapter-meta i:last-child",
            route: "jellycomics",
            pages: ".reading-content img.manga-page",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
