// SPDX-License-Identifier: Apache-2.0
//! Only the selected PixelDrain Dev item. No aliases or cross-site conversion.
#[path = "../../pixeldrain_com/src/guest.rs"]
mod guest;

use guest::PublicFile;
use omnira_regional_video::players::pixeldrain::Site;

const SITE: Site = Site::Dev;
omnira_source_sdk::export_extended_source!(PublicFile);
