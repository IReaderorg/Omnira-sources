//! Rust adaptation of src/all/saymanhwa. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.saymanhwa",
    name: "SayManhwa",
    lang: "multi",
    origins: &["https://saymanhwa.net", "https://saycomic.com"],
    nsfw: true,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Public episode links selected from the current series index.",
};

#[derive(Default)]
struct Provider;

impl mihon_episodes::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const MODE: mihon_episodes::Mode = mihon_episodes::Mode::Say;
}

type Extension = Guest<mihon_episodes::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
