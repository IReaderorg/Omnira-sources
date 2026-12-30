// SPDX-License-Identifier: Apache-2.0
//! Only the selected PixelDrain item. No aliases or cross-site conversion.
mod guest;

use guest::PublicFile;
use omnira_regional_video::players::pixeldrain::Site;

const SITE: Site = Site::Com;
omnira_source_sdk::export_extended_source!(PublicFile);
