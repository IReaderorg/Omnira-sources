//! See NOTICE.
use mihon_illustrated::{Guest, Site};
use mihon_wpmedia::{Config, Mode, Posts};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const MODE: Mode = Mode::Four;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.fourkhd",
            name: "4KHD",
            lang: "multi",
            kind: "manga",
            origins: &["https://www.4khd.com"],
            latest: true,
            direction: "ltr",
            nsfw: true,
            description: "4KHD modified and newly published posts.",
        }
    }
}
type Extension = Guest<Posts<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
