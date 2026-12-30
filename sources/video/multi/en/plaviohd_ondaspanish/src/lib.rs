// SPDX-License-Identifier: Apache-2.0
//! Independent implementation of the OndaSpanish PlavioHD registration by Kotlinsyd.
//! See MIGRATIONS.md#regional-video-drafts for the upstream revision and scope.
use omnira_regional_video::{
    Guest,
    plavio::{Channel, Plavio},
};

struct Registration;
impl Channel for Registration {
    const NAME: &'static str = "OndaSpanish";
    const ID: &'static str = "org.omnira.en.plaviohd_ondaspanish";
}

omnira_source_sdk::export_extended_source!(Guest<Plavio<Registration>, 4>);
