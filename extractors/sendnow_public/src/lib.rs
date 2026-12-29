// SPDX-License-Identifier: Apache-2.0
//! SendNow has an independent origin, installation, and extractor grant.
#[path = "../../mediafire_public/src/page.rs"]
mod page;
mod player;
pub mod routes;

use player::PublicService;

const SITE: routes::Service = routes::Service::SendNow;
omnira_source_sdk::export_extended_source!(PublicService);
