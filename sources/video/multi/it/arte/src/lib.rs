// SPDX-License-Identifier: GPL-3.0-or-later
struct Locale;

impl arte_emac::Language for Locale {
    const CODE: &'static str = "it";
    const ID: &'static str = "org.omnira.it.arte";
    const DESCRIPTION: &'static str = "Film e serie dal catalogo pubblico di ARTE.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("CIN", "Cinema"),
        ("SER", "Serie"),
        ("HIS", "Storia"),
        ("SCI", "Scienza"),
        ("CPO", "Cultura e pop"),
        ("DEC", "Scoperta del mondo"),
        ("ACT", "Attualità e società"),
    ];
}

type Guest = europe_video::Video<arte_emac::Arte<Locale>>;
omnira_source_sdk::export_extended_source!(Guest);
