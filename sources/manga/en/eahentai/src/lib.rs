//! Public album reader. See NOTICE.
use mihon_illustrated::{Guest, Site};
static SITE: Site = Site {
    id: "org.omnira.en.eahentai",
    name: "EAHentai",
    lang: "en",
    kind: "manga",
    direction: "rtl",
    nsfw: true,
    latest: true,
    origins: &["https://eahentai.com", "https://i.eahentai.com"],
    description: "Mature galleries and album indexes.",
};
#[derive(Default)]
struct Provider;
impl mihon_editions::Config for Provider {
    const FEED: mihon_editions::Feed = mihon_editions::Feed::Album;
    fn site() -> &'static Site {
        &SITE
    }
}
type Extension = Guest<mihon_editions::Family<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
