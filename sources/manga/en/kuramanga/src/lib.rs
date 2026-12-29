// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/kuramanga at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.kuramanga";
const NAME: &str = "KuraManga";
const LANG: &str = "en";
const SITE: &str = "https://kuramanga.com";
const BASE: &str = "https://kuramanga.com";
const SLUG: &str = "kuramanga";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "KuraManga · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    ["/","a.sp-card",".",".sp-cap h3","img@src",""],
    ["/{pagequery}",".update-list .update-row","a.update-series-link","a.update-series-link","img@src","a[data-lu-next]:not(.is-disabled)"],
    ["/search?ajax=1&page={n}&name={q}&adult=0","","","","",""],
];
const INFO: [&str; 6] = ["h1.manga-title","meta[property='og:image']@content",""," .mp-synopsis, .summary-inner",".mp-status",".genre-list a.genre-chip"];
const INDEX: [&str; 4] = [".chapter-list .chapter-item","a","a","time"];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#chapterImages img";
const ATTRIBUTES: &[&str] = &["data-src","src"];
type ChoiceSet = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
const CHOICES: &[ChoiceSet] = &[
    ("genre", "Genre", &[("+100 Chapter", "+100 Chapter"), ("Ability", "Ability"), ("Academy", "Academy"), ("Acting", "Acting"), ("Action", "Action"), ("Adaptation", "Adaptation"), ("Adult", "Adult"), ("Adventure", "Adventure"), ("Ai", "Ai"), ("Aliens", "Aliens"), ("Animals", "Animals"), ("Anthology", "Anthology"), ("Apocalypse", "Apocalypse"), ("Award Winning", "Award Winning"), ("Battleofintellect", "Battleofintellect"), ("BDSM", "BDSM"), ("BL", "BL"), ("Borderline H", "Borderline H"), ("Boys Love", "Boys Love"), ("Bullying", "Bullying"), ("Campus", "Campus"), ("Cheating/infidelity", "Cheating/infidelity"), ("Cohabitation", "Cohabitation"), ("College", "College"), ("College life", "College life"), ("Comedy", "Comedy"), ("Comic", "Comic"), ("Cooking", "Cooking"), ("Crazy MC", "Crazy MC"), ("Crime", "Crime"), ("Crossdressing", "Crossdressing"), ("Cultivation", "Cultivation"), ("Curse", "Curse"), ("Dark Fantasy", "Dark Fantasy"), ("Darkfantasy", "Darkfantasy"), ("Delinquents", "Delinquents"), ("Demon", "Demon"), ("Demons", "Demons"), ("Difference in Status", "Difference in Status"), ("Doujinshi", "Doujinshi"), ("Drama", "Drama"), ("Dungeons", "Dungeons"), ("Ecchi", "Ecchi"), ("Elementals", "Elementals"), ("Elf", "Elf"), ("Explicit Sex", "Explicit Sex"), ("Family", "Family"), ("Fantasia", "Fantasia"), ("Fantasy", "Fantasy"), ("Fight", "Fight"), ("Folklore", "Folklore"), ("Friday Webtoons", "Friday Webtoons"), ("Full Color", "Full Color"), ("Game", "Game"), ("Gamelit", "Gamelit"), ("Gang", "Gang"), ("Gender Bender", "Gender Bender"), ("Genderswap", "Genderswap"), ("Genius", "Genius"), ("Genius MC", "Genius MC"), ("Ghosts", "Ghosts"), ("Girls Love", "Girls Love"), ("GL", "GL"), ("Gore", "Gore"), ("Growth", "Growth"), ("Guideverse", "Guideverse"), ("Hardcore", "Hardcore"), ("Harem", "Harem"), ("Hentai", "Hentai"), ("Hidden", "Hidden"), ("Historical", "Historical"), ("Horror", "Horror"), ("Humiliation", "Humiliation"), ("Hunter", "Hunter"), ("Hunters", "Hunters"), ("Hypnosis", "Hypnosis"), ("Idols", "Idols"), ("Illusion", "Illusion"), ("Incest", "Incest"), ("Isekai", "Isekai"), ("Josei", "Josei"), ("Legendary", "Legendary"), ("Live", "Live"), ("Long Strip", "Long Strip"), ("Love Triangle", "Love Triangle"), ("Mafia", "Mafia"), ("Magic", "Magic"), ("Magical", "Magical"), ("Manhua", "Manhua"), ("Manhwa", "Manhwa"), ("Married Woman", "Married Woman"), ("Martial Arts", "Martial Arts"), ("Mature", "Mature"), ("Mecha", "Mecha"), ("Medical", "Medical"), ("Milf", "Milf"), ("Military", "Military"), ("Modernfantasy", "Modernfantasy"), ("Money", "Money"), ("Monster Girls", "Monster Girls"), ("Monsters", "Monsters"), ("Mother", "Mother"), ("Mother and Daughter", "Mother and Daughter"), ("Murim", "Murim"), ("Music", "Music"), ("Mystery", "Mystery"), ("Myth", "Myth"), ("Necromancer", "Necromancer"), ("Netori", "Netori"), ("Nonhumanbeings", "Nonhumanbeings"), ("Novel Adaptation", "Novel Adaptation"), ("Ntl", "Ntl"), ("NTR", "NTR"), ("Office", "Office"), ("Office Workers", "Office Workers"), ("Omegaverse", "Omegaverse"), ("One shot", "One shot"), ("Original Novel", "Original Novel"), ("Overpowered", "Overpowered"), ("Overpoweredmc", "Overpoweredmc"), ("Philosophical", "Philosophical"), ("Politics", "Politics"), ("Post-Apocalyptic", "Post-Apocalyptic"), ("Psychological", "Psychological"), ("Raw", "Raw"), ("Reborn", "Reborn"), ("Regression", "Regression"), ("Reincarnation", "Reincarnation"), ("Returner", "Returner"), ("Revenge", "Revenge"), ("Reverse Harem", "Reverse Harem"), ("Robots", "Robots"), ("Romance", "Romance"), ("Royal family", "Royal family"), ("School", "School"), ("School Life", "School Life"), ("Schoollife", "Schoollife"), ("Sci-Fi", "Sci-Fi"), ("Seinen", "Seinen"), ("Serial", "Serial"), ("Short Story", "Short Story"), ("Shoujo", "Shoujo"), ("Shounen", "Shounen"), ("Shounen Ai", "Shounen Ai"), ("Showbiz", "Showbiz"), ("Sisters", "Sisters"), ("Slice of Life", "Slice of Life"), ("Sm", "Sm"), ("Smut", "Smut"), ("Sport", "Sport"), ("Sports", "Sports"), ("Stepmother", "Stepmother"), ("Superhero", "Superhero"), ("Supernatural", "Supernatural"), ("Superpower", "Superpower"), ("Survival", "Survival"), ("Swapping", "Swapping"), ("Swordsman", "Swordsman"), ("System", "System"), ("Teacher", "Teacher"), ("Threesome", "Threesome"), ("Thriller", "Thriller"), ("Time Travel", "Time Travel"), ("Tower", "Tower"), ("Traditional Games", "Traditional Games"), ("Tragedy", "Tragedy"), ("Training", "Training"), ("Transmigration", "Transmigration"), ("Uncensored", "Uncensored"), ("Urban", "Urban"), ("Vampires", "Vampires"), ("Video Games", "Video Games"), ("Villain", "Villain"), ("Villainess", "Villainess"), ("Violence", "Violence"), ("Virtual Reality", "Virtual Reality"), ("Visualshock", "Visualshock"), ("Web Comic", "Web Comic"), ("Webtoon", "Webtoon"), ("Webtoons", "Webtoons"), ("Wholesome", "Wholesome"), ("Workplace", "Workplace"), ("Wuxia", "Wuxia"), ("Xuanhuan", "Xuanhuan"), ("Yaoi", "Yaoi"), ("Yuri", "Yuri"), ("Zombies", "Zombies")]),
    ("status", "Status", &[("Ongoing", "ongoing"), ("Completed", "completed"), ("Hiatus", "hiatus"), ("On Hold", "on_hold"), ("Canceled", "canceled")]),
];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
