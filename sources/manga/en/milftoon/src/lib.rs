//! Literal route data reader. See NOTICE.
use mihon_illustrated::{Guest, Site};
static SITE: Site = Site {
    id: "org.omnira.en.milftoon",
    name: "Milftoon",
    lang: "en",
    kind: "manga",
    direction: "ltr",
    nsfw: true,
    latest: true,
    origins: &["https://milftoon.xxx", "https://fdc1.azhentai.com"],
    description: "Mature illustrated works with a public chapter index.",
};
#[derive(Default)]
struct Provider;
impl mihon_editions::Config for Provider {
    const FEED: mihon_editions::Feed = mihon_editions::Feed::Route;
    fn site() -> &'static Site {
        &SITE
    }
}
type Extension = Guest<mihon_editions::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
