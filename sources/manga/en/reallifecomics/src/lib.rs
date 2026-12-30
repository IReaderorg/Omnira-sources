//! Rust adaptation of src/en/reallifecomics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.reallifecomics",
    name: "Real Life Comics",
    lang: "en",
    origins: &["https://reallifecomics.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Annual webcomic archives and individual strips.",
};

#[derive(Default)]
struct Provider;

impl mihon_calendar::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const COMMIT_STRIP: bool = false;
}

type Extension = Guest<mihon_calendar::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
