//! Rust adaptation of src/all/commitstrip. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.commitstrip",
    name: "Commit Strip",
    lang: "multi",
    origins: &["https://www.commitstrip.com", "https://i.imgur.com"],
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
    const COMMIT_STRIP: bool = true;
}

type Extension = Guest<mihon_calendar::Family<Provider>, 5>;
omnira_source_sdk::export_extended_source!(Extension);
