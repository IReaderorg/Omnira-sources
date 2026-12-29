//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/vi/truyentuoitho (Dto.kt, TruyenTuoiTho.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.vi.truyentuoitho",
        name: "TruyenTuoiTho",
        language: "vi",
        origin: "https://truyentuoitho.com",
        base: "https://truyentuoitho.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjaxPaginated,
            manga_only: false,
            pages: "div.page-break img, li.blocks-gallery-item img, .reading-content .text-left:not(:has(.blocks-gallery-item)) img",
            route: "truyentuoitho",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
