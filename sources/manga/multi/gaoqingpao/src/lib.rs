//! See NOTICE.
use mihon_illustrated::{Guest, Site};
use mihon_wpmedia::{Config, Mode, Posts};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const MODE: Mode = Mode::Gao;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.gaoqingpao",
            name: "Gaoqingpao",
            lang: "multi",
            kind: "manga",
            origins: &["https://www.gaoqingpao.com", "https://img.gaoqingpao.com"],
            latest: false,
            direction: "ltr",
            nsfw: true,
            description: "Gaoqingpao post search and image galleries.",
        }
    }
}
type Extension = Guest<Posts<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
