// Adapted from IReader-extensions. This Source Code Form is subject to
// the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was
// not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_madara::{Factory, Madara, Profile};

#[derive(Default)]
struct Origin;

impl Profile for Origin {
    const ID: &'static str = "org.omnira.es.tunovelaligera";
    const VERSION: u32 = 2;
    const NAME: &'static str = "TuNovelaLigera";
    const LANGUAGE: &'static str = "es";
    const ORIGIN: &'static str = "https://tunovelaligera.com";
    const ARCHIVE: &'static str = "novelas";
    const ADULT: bool = true;
    const INDEX: omnira_template_madara::Index = omnira_template_madara::Index::ListCategoryPosts;
}

omnira_source_sdk::export_extended_source!(
    Factory<Madara<Origin>>,
    ireader_ids = [948400227371517555]
);
