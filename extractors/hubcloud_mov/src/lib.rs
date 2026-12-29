// SPDX-License-Identifier: GPL-3.0-or-later
//! HubCloud MOV. Only the original, selected public file-page origin is granted.
mod controls;
mod lookup;
#[path = "../../mediafire_public/src/reference.rs"]
pub mod mediafire;
#[path = "../../mediafire_public/src/page.rs"]
mod page;
pub mod reference;
mod result;
#[path = "../../sendnow_public/src/routes.rs"]
pub mod services;

use lookup::FileService;
use reference::{Family, Site};

const SITE: Site = Site {
    family: Family::Hub,
    origin: "https://hubcloud.mov",
    name: "HubCloud MOV",
    source: "org.omnira.en.hubcloudmov",
};
omnira_source_sdk::export_extended_source!(FileService);
