// SPDX-License-Identifier: GPL-3.0-or-later
struct Locale;

impl arte_emac::Language for Locale {
    const CODE: &'static str = "pl";
    const ID: &'static str = "org.omnira.pl.arte";
    const DESCRIPTION: &'static str = "Filmy i seriale z publicznego katalogu ARTE.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("CIN", "Kino"),
        ("SER", "Seriale"),
        ("HIS", "Historia"),
        ("SCI", "Nauka"),
        ("CPO", "Kultura i pop"),
        ("DEC", "Odkrywanie świata"),
        ("ACT", "Aktualności i społeczeństwo"),
    ];
}

type Guest = europe_video::Video<arte_emac::Arte<Locale>>;
omnira_source_sdk::export_extended_source!(Guest);
