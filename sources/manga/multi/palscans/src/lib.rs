//! Rust adaptation of src/all/palscans. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.palscans",
    name: "PALScans",
    lang: "multi",
    origins: &["https://palscans.org"],
    nsfw: false,
    latest: true,
    direction: "vertical",
    kind: "manga",
    description: "Localized series and public chapter pages.",
};

#[derive(Default)]
struct Provider;

impl mihon_chapters::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const PAL: bool = true;
}

type Extension = Guest<mihon_chapters::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
