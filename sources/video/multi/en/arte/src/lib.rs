// SPDX-License-Identifier: GPL-3.0-or-later
struct Locale;

impl arte_emac::Language for Locale {
    const CODE: &'static str = "en";
    const ID: &'static str = "org.omnira.en.arte";
    const DESCRIPTION: &'static str = "Films and series from the public ARTE catalogue.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("CIN", "Cinema"),
        ("SER", "Series"),
        ("HIS", "History"),
        ("SCI", "Science"),
        ("CPO", "Culture and pop"),
        ("DEC", "Discovery"),
        ("ACT", "News and society"),
    ];
}

type Guest = europe_video::Video<arte_emac::Arte<Locale>>;
omnira_source_sdk::export_extended_source!(Guest);
