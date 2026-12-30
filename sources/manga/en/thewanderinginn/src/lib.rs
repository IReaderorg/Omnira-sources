//! Main and mini comics. See NOTICE.
use mihon_illustrated::{Guest, Site};
static SITE: Site = Site {
    id: "org.omnira.en.thewanderinginn",
    name: "The Wandering Inn",
    lang: "en",
    kind: "manga",
    nsfw: false,
    latest: false,
    direction: "ltr",
    origins: &["https://webcomic.wanderinginn.com"],
    description: "Main comic and mini comics grouped by public WordPress terms.",
};
#[derive(Default)]
struct Provider;
impl mihon_books::Config for Provider {
    const SERIES: mihon_books::Series = mihon_books::Series::Inn;
    fn site() -> &'static Site {
        &SITE
    }
}
type Extension = Guest<mihon_books::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
