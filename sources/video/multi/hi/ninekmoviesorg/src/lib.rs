// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../ninekmovies/src/article.rs"]
mod article;
use film_controls::Feed;
use omnira_regional_video::{Guest, web::Hosted};

const ID: &str = "org.omnira.hi.ninekmoviesorg";
const KEY: &str = "ninekmoviesorg";
const NAME: &str = "9kMovies Org";
const BASE: &str = "https://9kmovies.org";

omnira_source_sdk::export_extended_source!(Guest<Hosted<Feed<article::NineK>>, 4>);
