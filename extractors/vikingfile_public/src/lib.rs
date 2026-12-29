// SPDX-License-Identifier: Apache-2.0
//! VikingFile has an independent origin, installation, and extractor grant.
#[path = "../../mediafire_public/src/page.rs"]
mod page;
#[path = "../../sendnow_public/src/player.rs"]
mod player;
#[path = "../../sendnow_public/src/routes.rs"]
pub mod routes;

use player::PublicService;

const SITE: routes::Service = routes::Service::VikingFile;
omnira_source_sdk::export_extended_source!(PublicService);
