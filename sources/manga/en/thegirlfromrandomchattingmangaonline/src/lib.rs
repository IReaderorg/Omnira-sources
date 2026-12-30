//! Rust adaptation of src/en/thegirlfromrandomchattingmangaonline. See NOTICE.
use mihon_illustrated::{Guest, Site};

static SITE: Site = Site {
    id: "org.omnira.en.thegirlfromrandomchattingmangaonline",
    name: "The Girl from Random Chatting Manga Online",
    lang: "en",
    origins: &["https://thegirlfromrandomchatting.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Single series and public WordPress chapter list.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 3>;
omnira_source_sdk::export_extended_source!(Extension);
