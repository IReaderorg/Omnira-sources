//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/tr/lunascans (LunaScans.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.tr.lunascans",
        name: "Luna Scans",
        language: "tr",
        origin: "https://tuhafscans.com",
        base: "https://tuhafscans.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            html: true,
            chapters: "#tuhaf-chapter-grid a.tuhaf-ch-item, li.wp-manga-chapter",
            route: "lunascans",
            chapter_title: ".tuhaf-ch-name",
            chapter_date: ".tuhaf-ch-date, span.chapter-release-date",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
