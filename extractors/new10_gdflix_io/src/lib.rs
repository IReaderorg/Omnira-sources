// SPDX-License-Identifier: GPL-3.0-or-later
//! GDFlix 10 IO. Only the original, selected public file-page origin is granted.
#[path = "../../hubcloud_mov/src/controls.rs"]
mod controls;
#[path = "../../hubcloud_mov/src/lookup.rs"]
mod lookup;
#[path = "../../mediafire_public/src/reference.rs"]
pub mod mediafire;
#[path = "../../mediafire_public/src/page.rs"]
mod page;
#[path = "../../hubcloud_mov/src/reference.rs"]
pub mod reference;
#[path = "../../hubcloud_mov/src/result.rs"]
mod result;
#[path = "../../sendnow_public/src/routes.rs"]
pub mod services;

use lookup::FileService;
use reference::{Family, Site};

const SITE: Site = Site {
    family: Family::File,
    origin: "https://new10.gdflix.io",
    name: "GDFlix 10 IO",
    source: "org.omnira.en.new10gdflixio",
};
omnira_source_sdk::export_extended_source!(FileService);
