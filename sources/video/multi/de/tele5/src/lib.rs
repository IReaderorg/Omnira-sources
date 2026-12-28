// SPDX-License-Identifier: GPL-3.0-or-later
struct Channel;

impl discovery_aurora::Channel for Channel {
    const ID: &'static str = "org.omnira.de.tele5";
    const NAME: &'static str = "Tele5";
    const ORIGIN: &'static str = "https://tele5.de";
    const ENVIRONMENT: &'static str = "tele5";
    const LIBRARY: &'static str = "mediathek";
}

type Guest = discovery_aurora::Guest<Channel>;
omnira_source_sdk::export_extended_source!(Guest);
