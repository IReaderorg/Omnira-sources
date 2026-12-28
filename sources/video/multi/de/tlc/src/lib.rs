// SPDX-License-Identifier: GPL-3.0-or-later
struct Channel;

impl discovery_aurora::Channel for Channel {
    const ID: &'static str = "org.omnira.de.tlc";
    const NAME: &'static str = "TLC";
    const ORIGIN: &'static str = "https://tlc.de";
    const ENVIRONMENT: &'static str = "tlcde";
    const LIBRARY: &'static str = "sendungen";
}

type Guest = discovery_aurora::Guest<Channel>;
omnira_source_sdk::export_extended_source!(Guest);
