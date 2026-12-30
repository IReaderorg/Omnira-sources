// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_pages::{books, paged_books};

#[test]
fn only_an_explicit_next_page_survives_an_empty_result() -> Result<(), String> {
    assert!(!books(Vec::new(), true)?.has_next_page);
    assert!(paged_books(Vec::new(), true)?.has_next_page);
    assert!(!paged_books(Vec::new(), false)?.has_next_page);
    Ok(())
}
