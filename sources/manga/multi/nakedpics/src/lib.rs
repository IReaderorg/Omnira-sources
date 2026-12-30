//! Rust adaptation of src/all/nakedpics. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.nakedpics",
    name: "NakedPics",
    lang: "multi",
    origins: &["https://hotnakedwomen.com"],
    nsfw: true,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Mature single-gallery reader with ordered links.",
};

#[derive(Default)]
struct Provider;

impl mihon_gallery::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const SOURCE: mihon_gallery::Source = mihon_gallery::Source::Naked;
}

type Extension = Guest<mihon_gallery::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
