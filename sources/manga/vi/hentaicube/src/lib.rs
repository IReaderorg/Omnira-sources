//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/vi/hentaicube (Dto.kt, HentaiCB.kt) and lib-multisrc/madara.
//! Upstream Mihon IDs (attribution only): 823638192569572166.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::{ChapterMode, Madara};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.vi.hentaicube",
        name: "CBHentai",
        language: "vi",
        origin: "https://2tencb.pro",
        base: "https://2tencb.pro",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::MangaAjaxPaginated,
            directory: "read",
            manga_only: false,
            status: "",
            author: "div.author-content a[rel=tag]",
            route: "hentaicube",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
