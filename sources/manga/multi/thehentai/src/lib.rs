//! Portuguese and English viewer registration. See NOTICE.
use mihon_illustrated::{Guest, Site};
use mihon_photos::{Config, Kind, Photos};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const KIND: Kind = Kind::Viewer;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.thehentai",
            name: "The Hentai",
            lang: "multi",
            kind: "manga",
            direction: "ltr",
            nsfw: true,
            latest: false,
            origins: &["https://thehentai.net", "https://en.thehentai.net"],
            description: "Portuguese and English category galleries with linked viewer pages.",
        }
    }
}
type Extension = Guest<Photos<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
