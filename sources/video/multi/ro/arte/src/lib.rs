// SPDX-License-Identifier: GPL-3.0-or-later
struct Locale;

impl arte_emac::Language for Locale {
    const CODE: &'static str = "ro";
    const ID: &'static str = "org.omnira.ro.arte";
    const DESCRIPTION: &'static str = "Filme și seriale din catalogul public ARTE.";
    const SECTIONS: &'static [(&'static str, &'static str)] = &[
        ("CIN", "Cinema"),
        ("SER", "Seriale"),
        ("HIS", "Istorie"),
        ("SCI", "Știință"),
        ("CPO", "Cultură și pop"),
        ("DEC", "Descoperă lumea"),
        ("ACT", "Actualitate și societate"),
    ];
}

type Guest = europe_video::Video<arte_emac::Arte<Locale>>;
omnira_source_sdk::export_extended_source!(Guest);
