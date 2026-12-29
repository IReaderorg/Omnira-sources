// SPDX-License-Identifier: Apache-2.0
//! Only the selected Goodstream UNO player page uses this extractor's host grant.
#[path = "../../mediafire_public/src/page.rs"]
mod page;
#[path = "../../jwplayer_public/src/guest.rs"]
mod guest;

use guest::VisiblePlayer;
use omnira_regional_video::players;

const SITE: players::Player = players::GOODSTREAM_UNO;
omnira_source_sdk::export_extended_source!(VisiblePlayer);
