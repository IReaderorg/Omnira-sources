//! Project explicit Archive episode labels. Never infer a season from the
//! order of files, resolution, dates or unrelated digits in the title.

fn positive(s: &str) -> Option<u32> {
    s.parse().ok().filter(|n| (1..=999_999).contains(n))
}

pub(super) fn numbers(label: &str) -> Option<(Option<u32>, u32)> {
    let label = label.to_ascii_lowercase();
    let mut season = None;
    let mut episode = None;
    let mut full_episode = false;
    let mut tokens = label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .peekable();
    while let Some(word) = tokens.next() {
        let (tag, tail) = word.split_at(word.bytes().take_while(u8::is_ascii_alphabetic).count());
        if !matches!(tag, "s" | "season" | "episode" | "e") {
            continue;
        }
        let digits = if tail.is_empty() {
            let Some(&next) = tokens.peek() else { continue };
            if !next.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            tokens.next()?
        } else {
            tail
        };
        match tag {
            "s" | "season" => {
                let (n, e) = digits
                    .split_once('e')
                    .map_or((digits, None), |(a, b)| (a, Some(b)));
                if season.replace(positive(n)?).is_some() {
                    return None;
                }
                if let Some(e) = e
                    && episode.replace(positive(e)?).is_some()
                {
                    return None;
                }
            }
            _ => {
                if episode.replace(positive(digits)?).is_some() {
                    return None;
                }
                full_episode = tag == "episode";
            }
        }
        if episode.is_some() && tokens.peek().is_some_and(|s| positive(s).is_some()) {
            return None;
        }
    }
    (full_episode || season.is_some()).then_some((season, episode?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_named_unambiguous_coordinates() {
        for name in [
            "Film.S02E17",
            "Film S02 E17",
            "Season 2 Episode 17",
            "Episode17 Season2",
        ] {
            assert_eq!(numbers(name), Some((Some(2), 17)));
        }
        assert_eq!(numbers("Day 3 Episode 04"), Some((None, 4)));
        for bad in [
            "Film 1956 1080p",
            "Episode 4-6",
            "S02E17 E18",
            "Season 7",
            "E12",
            "S0E1",
        ] {
            assert_eq!(numbers(bad), None);
        }
    }
}
