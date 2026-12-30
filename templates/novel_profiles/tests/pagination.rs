// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::{book_page, catalog_page};

#[test]
fn only_an_explicit_next_page_survives_an_empty_result() {
    assert!(!book_page(Vec::new(), true).has_next_page);
    assert!(catalog_page(Vec::new(), true).has_next_page);
    assert!(!catalog_page(Vec::new(), false).has_next_page);
}
