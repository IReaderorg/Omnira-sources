//! CosplayTele galleries. See NOTICE.
use mihon_illustrated::{Guest, Site};
use mihon_photos::{Config, Kind, Photos};
#[derive(Default)]
struct Provider;
impl Config for Provider {
    const KIND: Kind = Kind::Tele;
    fn site() -> &'static Site {
        &Site {
            id: "org.omnira.multi.cosplaytele",
            name: "CosplayTele",
            lang: "multi",
            kind: "manga",
            direction: "ltr",
            nsfw: true,
            latest: true,
            origins: &["https://cosplaytele.com"],
            description: "CosplayTele popular, category and tag galleries.",
        }
    }
}
type Extension = Guest<Photos<Provider>, 3>;
omnira_source_sdk::export_extended_source!(Extension);
