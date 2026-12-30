//! See NOTICE.
use mihon_illustrated::{Guest, Site};
use mihon_wpmedia::{Config, Mode, Posts};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const MODE: Mode = Mode::Bara;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.baramangaonline",
            name: "Bara Manga Online",
            lang: "multi",
            kind: "manga",
            origins: &["https://baramangaonline.com"],
            latest: false,
            direction: "rtl",
            nsfw: true,
            description: "Bara Manga Online language and category search.",
        }
    }
}
type Extension = Guest<Posts<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
