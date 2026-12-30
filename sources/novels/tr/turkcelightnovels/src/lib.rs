// Adapted from IReader-extensions. This Source Code Form is subject to
// the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was
// not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_madara::{Factory, Madara, Profile};

#[derive(Default)]
struct Origin;

impl Profile for Origin {
    const ID: &'static str = "org.omnira.tr.turkcelightnovels";
    const VERSION: u32 = 4;
    const NAME: &'static str = "TurkceLightNovels";
    const LANGUAGE: &'static str = "tr";
    const ORIGIN: &'static str = "https://turkcelightnovels.com";
    const ARCHIVE: &'static str = "light-novel";
}

omnira_source_sdk::export_extended_source!(
    Factory<Madara<Origin>>,
    ireader_ids = [76, 6268824866070402479]
);
