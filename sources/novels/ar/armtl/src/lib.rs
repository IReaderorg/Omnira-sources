// Adapted from IReader-extensions. This Source Code Form is subject to
// the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was
// not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_madara::{Factory, Madara, Profile};

#[derive(Default)]
struct Origin;

impl Profile for Origin {
    const ID: &'static str = "org.omnira.ar.armtl";
    const VERSION: u32 = 2;
    const NAME: &'static str = "ArMtl";
    const LANGUAGE: &'static str = "ar";
    const ORIGIN: &'static str = "https://ar-mtl.club";
}

omnira_source_sdk::export_extended_source!(
    Factory<Madara<Origin>>,
    ireader_ids = [46, 2849828800266938903]
);
