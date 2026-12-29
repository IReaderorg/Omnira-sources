//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/en/battleinfivesecondsaftermeeting (BattleInFiveSecondsAfterMeeting.kt) and lib-multisrc/madara.
use mihon_madara::{Guest, Profile, Site};
use mihon_madara::Madara;

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.en.battleinfivesecondsaftermeeting",
        name: "Battle In 5 Seconds After Meeting",
        language: "en",
        origin: "https://www.deatte5.com",
        base: "https://www.deatte5.com",
        nsfw: false,
        latest: false,
    };

    fn reader() -> Self::Family {
        Madara {
            title: "h1",
            status: "",
            author: "",
            artist: "",
            summary: ".synopsis p",
            cover: ".cover_managa img",
            tags: "",
            route: "battleinfivesecondsaftermeeting",
            chapters: ".main-chapter",
            chapter_title: ".chapter-content",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
