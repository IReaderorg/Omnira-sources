// SPDX-License-Identifier: GPL-3.0-or-later
//! Match Turkish programme titles against Turkish or unaccented queries.

pub fn fold(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| {
            Some(match c {
                'ı' => 'i',
                'ş' => 's',
                'ğ' => 'g',
                'ü' => 'u',
                'ö' => 'o',
                'ç' => 'c',
                '\u{307}' => return None,
                c => c,
            })
        })
        .collect()
}
