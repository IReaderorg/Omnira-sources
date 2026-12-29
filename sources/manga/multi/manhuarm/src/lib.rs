//! Apache-2.0. Adapted from Keiyoushi extensions-source@79b9d048914d
//! src/all/manhuarm (Manhuarm.kt) and lib-multisrc/manhuarm.
use mihon_madara::{Guest, Profile, Site};
use mihon_manhuarm::Manhuarm;

struct Edition1;

impl Profile for Edition1 {
    type Family = Manhuarm;
    const SITE: Site = Site {
        id: "org.omnira.ar.manhuarm",
        name: "Manhuarm",
        language: "ar",
        origin: "https://manhuarmtl.com",
        base: "https://manhuarmtl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Manhuarm::default()
    }
}

struct Edition2;

impl Profile for Edition2 {
    type Family = Manhuarm;
    const SITE: Site = Site {
        id: "org.omnira.en.manhuarm",
        name: "Manhuarm",
        language: "en",
        origin: "https://manhuarmtl.com",
        base: "https://manhuarmtl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Manhuarm::default()
    }
}

struct Edition3;

impl Profile for Edition3 {
    type Family = Manhuarm;
    const SITE: Site = Site {
        id: "org.omnira.es.manhuarm",
        name: "Manhuarm",
        language: "es",
        origin: "https://manhuarmtl.com",
        base: "https://manhuarmtl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Manhuarm::default()
    }
}

struct Edition4;

impl Profile for Edition4 {
    type Family = Manhuarm;
    const SITE: Site = Site {
        id: "org.omnira.fr.manhuarm",
        name: "Manhuarm",
        language: "fr",
        origin: "https://manhuarmtl.com",
        base: "https://manhuarmtl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Manhuarm::default()
    }
}

struct Edition5;

impl Profile for Edition5 {
    type Family = Manhuarm;
    const SITE: Site = Site {
        id: "org.omnira.id.manhuarm",
        name: "Manhuarm",
        language: "id",
        origin: "https://manhuarmtl.com",
        base: "https://manhuarmtl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Manhuarm::default()
    }
}

struct Edition6;

impl Profile for Edition6 {
    type Family = Manhuarm;
    const SITE: Site = Site {
        id: "org.omnira.it.manhuarm",
        name: "Manhuarm",
        language: "it",
        origin: "https://manhuarmtl.com",
        base: "https://manhuarmtl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Manhuarm::default()
    }
}

struct Edition7;

impl Profile for Edition7 {
    type Family = Manhuarm;
    const SITE: Site = Site {
        id: "org.omnira.pt-br.manhuarm",
        name: "Manhuarm",
        language: "pt-BR",
        origin: "https://manhuarmtl.com",
        base: "https://manhuarmtl.com",
        nsfw: true,
        latest: true,
    };

    fn reader() -> Self::Family {
        Manhuarm::default()
    }
}

use omnira_source_sdk::templates::{Variant, Variants};

struct Package;
impl Variants for Package {
    fn variants() -> Vec<Variant> {
        vec![
            Variant::extended::<Guest<Edition1>>(),
            Variant::extended::<Guest<Edition2>>(),
            Variant::extended::<Guest<Edition3>>(),
            Variant::extended::<Guest<Edition4>>(),
            Variant::extended::<Guest<Edition5>>(),
            Variant::extended::<Guest<Edition6>>(),
            Variant::extended::<Guest<Edition7>>(),
        ]
    }
}

omnira_source_sdk::export_source!(Package, dispatch_variants);
