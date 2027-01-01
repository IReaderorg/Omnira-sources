//! Archive books. See NOTICE.
use mihon_illustrated::{Guest, Site};
static SITE: Site = Site {
    id: "org.omnira.en.darthsdroids",
    name: "Darths & Droids",
    lang: "en",
    kind: "manga",
    nsfw: false,
    latest: false,
    direction: "ltr",
    origins: &["https://www.darthsanddroids.net"],
    description: "Archive books and chronological episodes.",
};
#[derive(Default)]
struct Provider;
impl mihon_books::Config for Provider {
    const SERIES: mihon_books::Series = mihon_books::Series::Droids;
    fn site() -> &'static Site {
        &SITE
    }
}
type Extension = Guest<mihon_books::Family<Provider>, 4>;
omnira_source_sdk::export_extended_source!(Extension);
