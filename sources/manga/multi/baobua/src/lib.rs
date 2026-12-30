//! BaoBua galleries. See NOTICE.
use mihon_illustrated::{Guest, Site};
use mihon_photos::{Config, Kind, Photos};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const KIND: Kind = Kind::Bao;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.baobua",
            name: "BaoBua",
            lang: "multi",
            kind: "manga",
            direction: "ltr",
            nsfw: true,
            latest: false,
            origins: &["https://baobua.net"],
            description: "BaoBua category listings and paged galleries.",
        }
    }
}
type Extension = Guest<Photos<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
