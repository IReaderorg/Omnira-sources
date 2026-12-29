//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/grabberzone (GrabberZone.kt) and lib-multisrc/madara.
use mihon_madara::Madara;
use mihon_madara::{Guest, Profile, Site};

struct Provider;

impl Profile for Provider {
    type Family = Madara;
    const SITE: Site = Site {
        id: "org.omnira.multi.grabberzone",
        name: "Grabber Zone",
        language: "multi",
        origin: "https://grabber.zone",
        base: "https://grabber.zone",
        nsfw: false,
        latest: true,
    };

    fn reader() -> Self::Family {
        Madara {
            directory: "comics",
            chapter_title: "a + a",
            ..Default::default()
        }
    }
}

omnira_source_sdk::export_extended_source!(Guest<Provider>);
