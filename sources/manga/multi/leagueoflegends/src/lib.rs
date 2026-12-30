//! Rust adaptation of src/all/leagueoflegends. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.multi.leagueoflegends",
    name: "League of Legends",
    lang: "multi",
    origins: &[
        "https://universe.leagueoflegends.com",
        "https://universe-meeps.leagueoflegends.com",
        "https://universe-comics.leagueoflegends.com",
    ],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "League of Legends Universe comic series and one-shots in sixteen locales.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 5>;
omnira_source_sdk::export_extended_source!(Extension);
