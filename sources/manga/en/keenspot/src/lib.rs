//! TwoKinds archive. See NOTICE.
use mihon_illustrated::{Guest, Site};
static SITE: Site = Site {
    id: "org.omnira.en.keenspot",
    name: "Keenspot TwoKinds",
    lang: "en",
    kind: "manga",
    nsfw: false,
    latest: false,
    direction: "ltr",
    origins: &["https://twokinds.keenspot.com"],
    description: "TwoKinds archive in single pages or groups of twenty.",
};
#[derive(Default)]
struct Provider;
impl mihon_books::Config for Provider {
    const SERIES: mihon_books::Series = mihon_books::Series::TwoKinds;
    fn site() -> &'static Site {
        &SITE
    }
}
type Extension = Guest<mihon_books::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
