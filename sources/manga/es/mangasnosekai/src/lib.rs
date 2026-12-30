//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/es/mangasnosekai (Dto.kt, MangasNoSekai.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    const VERSION: u32 = 5;
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.es.mangasnosekai",
        name: "Mangas No Sekai",
        language: "es",
        origin: "https://mangasnosekai.com",
        base: "https://mangasnosekai.com",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            rows: "div.page-listing-item > div.row > div",
            link: "a[href]",
            next: "a.next.page-numbers",
            title: "div.thumble-container p.titleMangaSingle",
            status: "button.titleMangaSingle",
            author: "",
            summary: "#section-sinopsis > section > p",
            cover: "div.thumble-container img.img-responsive",
            genres: "",
            route: "mangasnosekai",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
