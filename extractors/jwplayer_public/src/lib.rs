// SPDX-License-Identifier: Apache-2.0
//! Only the selected JW Player player page uses this extractor's host grant.
#[path = "../../mediafire_public/src/page.rs"]
mod page;
mod guest;

use guest::VisiblePlayer;
use omnira_regional_video::players;

const SITE: players::Player = players::JWPLAYER;
omnira_source_sdk::export_extended_source!(VisiblePlayer);
