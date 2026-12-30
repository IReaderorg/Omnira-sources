//! Rust adaptation of src/all/inkrush. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.inkrush",
    name: "Inkwell",
    lang: "multi",
    origins: &["https://inkwelt.xyz"],
    nsfw: true,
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
    const PAL: bool = false;
}

type Extension = Guest<mihon_chapters::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
