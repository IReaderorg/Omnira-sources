// SPDX-License-Identifier: GPL-3.0-or-later
struct Channel;

impl discovery_aurora::Channel for Channel {
    const ID: &'static str = "org.omnira.de.dmax";
    const NAME: &'static str = "Dmax";
    const ORIGIN: &'static str = "https://dmax.de";
    const ENVIRONMENT: &'static str = "dmaxde";
    const LIBRARY: &'static str = "sendungen";
}

type Guest = discovery_aurora::Guest<Channel>;
omnira_source_sdk::export_extended_source!(Guest);
