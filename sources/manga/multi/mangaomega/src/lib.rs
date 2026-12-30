//! Public reading subset of Keiyoushi src/all/mangaomega. See NOTICE.
use mihon_illustrated::{Guest, Site};

mod reader;

static SITE: Site = Site {
    id: "org.omnira.multi.mangaomega",
    name: "Manga Omega",
    lang: "multi",
    origins: &["https://mangaomega.com"],
    nsfw: false,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "English and Spanish public chapters from complete catalogs of up to three WordPress pages.",
};

type Extension = Guest<reader::Provider, 1>;
omnira_source_sdk::export_extended_source!(Extension);
