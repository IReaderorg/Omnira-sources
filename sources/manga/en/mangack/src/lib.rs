//! See NOTICE.
use mihon_illustrated::{Guest, Site};
use mihon_wpmedia::{Config, Mode, Posts};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const MODE: Mode = Mode::Mangack;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.en.mangack",
            name: "Mangack",
            lang: "en",
            kind: "manga",
            origins: &["https://mangack.com", "https://cdn.black-clover.org"],
            latest: true,
            direction: "rtl",
            nsfw: false,
            description: "Mangack updates and chapter reader.",
        }
    }
}
type Extension = Guest<Posts<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
