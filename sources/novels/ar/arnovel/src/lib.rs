// Adapted from IReader-extensions. This Source Code Form is subject to
// the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was
// not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_madara::{Factory, Madara, Profile};

#[derive(Default)]
struct Origin;

impl Profile for Origin {
    const ID: &'static str = "org.omnira.ar.arnovel";
    const VERSION: u32 = 3;
    const NAME: &'static str = "ArNovel";
    const LANGUAGE: &'static str = "ar";
    const ORIGIN: &'static str = "https://ar-no.com";
    const INDEX: omnira_template_madara::Index = omnira_template_madara::Index::PerBook;
}

omnira_source_sdk::export_extended_source!(
    Factory<Madara<Origin>>,
    ireader_ids = [65, 3293873882157672578]
);
