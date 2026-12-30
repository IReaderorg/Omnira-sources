// Adapted from IReader-extensions. This Source Code Form is subject to
// the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was
// not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_madara::{Factory, Madara, Profile};

#[derive(Default)]
struct Origin;

impl Profile for Origin {
    const ID: &'static str = "org.omnira.en.readmtl";
    const VERSION: u32 = 3;
    const NAME: &'static str = "Readmtl";
    const LANGUAGE: &'static str = "en";
    const ORIGIN: &'static str = "https://readmtl.com";
    const POPULAR: bool = true;
    const HEADING: &'static str =
        "div.read-container .reading-content h3, #chapter-heading, .reading-content .text-center";
    // Keep both IReader identities on this origin. The original en/readmtl
    // guest (35) posts to the book when the theme's numeric ID is absent.
    const BOOK_POST_FALLBACK: bool = true;
}

omnira_source_sdk::export_extended_source!(
    Factory<Madara<Origin>>,
    ireader_ids = [46506295113007807, 35]
);
