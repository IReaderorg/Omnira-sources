//! Rust adaptation of src/all/zealplane. See NOTICE.
use mihon_illustrated::{Guest, Site};

const CLOUDINARY: &str = "https://res.cloudinary.com";

static SITE: Site = Site {
    id: "org.omnira.multi.zealplane",
    name: "ZealPlane",
    lang: "multi",
    origins: &[
        "https://www.zealplane.com",
        "https://api.zealplane.com",
        CLOUDINARY,
    ],
    nsfw: false,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "Series grouped from published projects with author and license information.",
};

mod reader;
use reader::Provider;

type Extension = Guest<Provider, 5>;
omnira_source_sdk::export_extended_source!(Extension);
