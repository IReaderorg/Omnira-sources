//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/vi/hongtrateam (HongTraTeam.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.vi.hongtrateam",
        name: "HongTraTeam",
        language: "vi",
        origin: "https://hongtrateam.com",
        base: "https://hongtrateam.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjax,
            directory: "truyen",
            genre: "the-loai",
            manga_only: false,
            rows: ".page-item-detail, .c-tabs-item__content",
            title: "h1",
            status: "",
            author: "",
            artist: "",
            summary: ".description-summary",
            cover: ".summary_image img",
            genres: ".genres-content a",
            chapter_date: ".chapter-release-date .timediff [title], .chapter-release-date .timediff",
            pages: ".reading-content img.wp-manga-chapter-img",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
