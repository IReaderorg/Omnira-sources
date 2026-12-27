use super::{BLENDER, BookItem, COMMONS, Page, media};
use nextreader_source_sdk::content::Track;
use nextreader_source_sdk::templates::media::Edition;

const SINTEL: &str = "0eb052d0-fd51-43e6-aa33-ecdbf77a5d40";
const BUNNY: &str = "6402b77c-b61f-4a06-96ca-c8420a2becf4";
const LLAMIGOS: &str = "23f3ef79-15dc-44c5-aa45-cf92e78a4509";

pub(super) struct Film {
    pub title: &'static str,
    pub author: &'static str,
    pub description: &'static str,
    pub parts: &'static [FilmPart],
    series: bool,
    watch: &'static str,
}

pub(super) struct FilmPart {
    pub title: &'static str,
    key: &'static str,
    files: Files,
}

// Only the reviewed progressive API results. No automatic URL substitution,
// discovery of related uploads or fallback to a different edition.
enum Files {
    PeerTube(&'static str, [(u64, u32); 5]),
    Commons(&'static str, &'static str, [u64; 3]),
}

pub(super) const CATALOG: [Film; 3] = [
    Film {
        title: "Big Buck Bunny",
        author: "Blender Foundation",
        watch: BUNNY,
        series: false,
        description: "A gentle rabbit turns the tables on three forest bullies.\n\nBig Buck Bunny © 2008 Blender Foundation, https://peach.blender.org/\nSunflower edition changes © 2013 Janus B. Kristensen, https://bbb3d.renderfarming.net/download.html\nBoth CC BY 3.0, https://creativecommons.org/licenses/by/3.0/\nUnedited playback from Blender Open Movies.",
        parts: &[FilmPart {
            key: "movie",
            title: "Big Buck Bunny",
            files: Files::PeerTube(
                BUNNY,
                [
                    (52_991_998, 30),
                    (70_264_747, 30),
                    (94_054_804, 30),
                    (153_020_278, 60),
                    (276_266_905, 60),
                ],
            ),
        }],
    },
    Film {
        title: "Caminandes",
        author: "Pablo Vazquez, Beorn Leonard, Francesco Siddi and Blender Institute",
        // The official Llamigos watch page anchors this series entry.
        watch: LLAMIGOS,
        series: true,
        description: "Koro the llama faces three obstacles in Patagonia, from a busy road to a hungry penguin.\n\n1. Llama Drama and 2. Gran Dillama by Pablo Vazquez, Beorn Leonard and Francesco Siddi. Music and sound by Jan Morgenstern. Wikimedia Commons transcodes, unchanged.\n1. CC BY 3.0, https://commons.wikimedia.org/?curid=29654117\n2. CC BY-SA 3.0, https://commons.wikimedia.org/?curid=36832192\nhttps://creativecommons.org/licenses/by-sa/3.0/\n\n3. Llamigos © Blender Institute, directed by Pablo Vazquez, produced by Ton Roosendaal. Music by Torin Borrowdale, sound by Sander Houtman. Unedited Blender Open Movies edition. https://video.blender.org/videos/watch/23f3ef79-15dc-44c5-aa45-cf92e78a4509\nEpisodes 1 and 3 use CC BY 3.0, https://creativecommons.org/licenses/by/3.0/",
        parts: &[
            FilmPart {
                key: "llama-drama",
                title: "Llama Drama",
                files: Files::Commons(
                    "d/d0",
                    "Caminandes-_Llama_Drama_-_Short_Movie.ogv",
                    [2_333_333, 4_749_930, 16_188_860],
                ),
            },
            FilmPart {
                key: "gran-dillama",
                title: "Gran Dillama",
                files: Files::Commons(
                    "7/7c",
                    "Caminandes_-_Gran_Dillama_-_Blender_Foundation%27s_new_Open_Movie.webm",
                    [6_263_305, 16_072_298, 52_154_985],
                ),
            },
            FilmPart {
                key: "llamigos",
                title: "Llamigos",
                files: Files::PeerTube(
                    LLAMIGOS,
                    [
                        (7_498_263, 24),
                        (11_861_921, 24),
                        (16_733_388, 24),
                        (29_113_055, 24),
                        (50_940_366, 24),
                    ],
                ),
            },
        ],
    },
    Film {
        title: "Sintel",
        author: "Blender Foundation",
        watch: SINTEL,
        series: false,
        description: concat!(
            "A young woman searches for a dragon she once rescued. The film includes its original credit scroll and has optional English subtitles.\n\n",
            "Sintel © Blender Foundation | durian.blender.org\n",
            "CC BY 3.0 https://creativecommons.org/licenses/by/3.0/\n",
            "Film and English subtitles: https://durian.blender.org/download/",
        ),
        parts: &[FilmPart {
            key: "movie",
            title: "Sintel",
            files: Files::PeerTube(
                SINTEL,
                [
                    (49_205_262, 24),
                    (83_747_601, 24),
                    (119_976_502, 24),
                    (199_888_486, 24),
                    (239_096_915, 24),
                ],
            ),
        }],
    },
];

impl Film {
    pub fn kind(&self) -> &'static str {
        if self.series { "Series" } else { "Movie" }
    }

    pub fn key(&self) -> String {
        format!("videos/watch/{}", self.watch)
    }

    pub fn url(&self) -> String {
        format!("{BLENDER}/{}", self.key())
    }

    pub fn item(&self) -> BookItem {
        BookItem {
            key: self.url(),
            title: self.title.into(),
            author: Some(self.author.into()),
            cover_url: Some(format!(
                "{BLENDER}/lazy-static/thumbnails/{}.jpg",
                self.watch
            )),
        }
    }

    pub fn page(&self) -> Page {
        let edition = if self.series {
            Edition::series()
        } else {
            Edition::movie()
        };
        let mut work = edition.work(&self.key(), self.title, Vec::new());
        let season = self
            .series
            .then(|| media::season("s1", "Season 1", Some(1)));
        for (i, part) in self.parts.iter().enumerate() {
            let segments = vec![edition.segment("main", part.tracks())];
            work.parts.push(match &season {
                Some(s) => edition.part_in(
                    s,
                    part.key,
                    part.title,
                    Some(&(i + 1).to_string()),
                    segments,
                ),
                None => edition.part(part.key, part.title, segments),
            });
        }
        work.collections.extend(season);
        work.into()
    }
}

impl FilmPart {
    fn tracks(&self) -> Vec<Track> {
        let mut tracks = Vec::new();
        let mut add = |width, height, format: &str, url, size, fps: Option<u32>| {
            let key = format!("{}-{height}p", self.key);
            let mut track = Track::file(&key, "video", &format!("{height}p"), url);
            track.format = Some(format.into());
            track.width = Some(width);
            track.height = Some(height);
            track.size = Some(size);
            track.frame_rate_milli = fps.map(|n| n * 1000);
            track.seekable = true;
            track.download = true;
            tracks.push(track);
        };
        match &self.files {
            Files::PeerTube(uuid, specs) => {
                let dimensions = if *uuid == SINTEL {
                    [
                        (562, 240),
                        (844, 360),
                        (1126, 480),
                        (1688, 720),
                        (1920, 818),
                    ]
                } else {
                    [
                        (426, 240),
                        (640, 360),
                        (852, 480),
                        (1280, 720),
                        (1920, 1080),
                    ]
                };
                for ((width, height), &(size, fps)) in dimensions.into_iter().zip(specs) {
                    let url = format!("{BLENDER}/object-storage/web_videos/{uuid}-{height}.mp4");
                    add(width, height, "mp4", url, size, Some(fps));
                }
                if *uuid == SINTEL {
                    for track in &mut tracks {
                        track.duration_ms = Some(888_000);
                    }
                    let mut caption = media::subtitle(
                        "sintel-en",
                        "en",
                        "srt",
                        format!(
                            "{}/wp-content/content/subtitles/sintel_en.srt",
                            super::DURIAN
                        ),
                    );
                    caption.label = "English".into();
                    caption.size = Some(1514);
                    tracks.push(caption);
                }
            }
            Files::Commons(path, file, sizes) => {
                for ((width, height), &size) in [(426, 240), (854, 480), (1920, 1080)]
                    .into_iter()
                    .zip(sizes)
                {
                    let url = format!(
                        "{COMMONS}/wikipedia/commons/transcoded/{path}/{file}/{file}.{height}p.vp9.webm"
                    );
                    add(width, height, "webm", url, size, None);
                }
            }
        }
        tracks
    }
}
