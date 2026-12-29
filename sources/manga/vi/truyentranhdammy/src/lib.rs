//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/vi/truyentranhdammy (TruyenTranhDamMy.kt) and lib-multisrc/madara.
use mihon_madara::{ChapterMode, Madara};
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.vi.truyentranhdammy",
        name: "Truyện tranh đam mỹ",
        language: "vi",
        origin: "https://truyentranhdammy.site",
        base: "https://truyentranhdammy.site",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            mode: ChapterMode::AdminAjax,
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
