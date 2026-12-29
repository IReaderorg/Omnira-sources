// SPDX-License-Identifier: GPL-3.0-or-later
//! MultiCloud New3. Only the original, selected public file-page origin is granted.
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
    family: Family::MultiCloud,
    origin: "https://new3.multicloudlinks.com",
    name: "MultiCloud New3",
    source: "org.omnira.en.new3multicloudlinkscom",
};
omnira_source_sdk::export_extended_source!(FileService);
