//! What is typed into a search, word by word: each has to be there, in any
//! order and wherever. One rule for the library, the device's shelf, the
//! archive and the podcasts, and the same as in kessler ios (`Sought` in its
//! `Music.swift`): change both together.
//!
//! Signs do not count, on either side: `acdc` is AC/DC, `dont` is „Don't",
//! and the dash typed between an artist and a title is not looked for.

use std::collections::HashMap;

use super::fold;

/// Said or left out, or written „&": looked for only where nothing else is.
const FILLERS: [&str; 3] = ["and", "und", "the"];

/// The words of a search.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sought {
    words: Vec<String>,
    /// Nothing but signs was typed („!!!"): those are looked for as they
    /// stand, everything else without them.
    signs: bool,
}

impl Sought {
    pub fn new(query: &str) -> Sought {
        let said: Vec<String> = query.split_whitespace().map(plain).filter(|w| !w.trim().is_empty()).collect();
        if said.is_empty() {
            let words: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
            return Sought { signs: !words.is_empty(), words };
        }
        let telling: Vec<String> = said.iter().filter(|w| !FILLERS.contains(&w.as_str())).cloned().collect();
        Sought { words: if telling.is_empty() { said } else { telling }, signs: false }
    }

    /// Whether every word stands somewhere in `texts`, each anywhere; asked
    /// nothing, everything answers.
    pub fn is_in(&self, texts: &[&str]) -> bool {
        if self.words.is_empty() {
            return true;
        }
        let texts: Vec<String> = texts.iter().map(|t| if self.signs { fold(t) } else { plain(t) }).collect();
        self.words.iter().all(|w| texts.iter().any(|t| t.contains(w.as_str())))
    }

    /// The words, for the database to look for in what [`stored`] wrote.
    pub fn words(&self) -> &[String] {
        &self.words
    }
}

/// What the database keeps of a track to look through: its texts folded, and
/// once more without signs where they have any.
///
/// The separator is a character no tag will contain, so a word cannot match
/// across the seam between, say, an album's last letter and a title's first.
pub fn stored(texts: &[&str]) -> String {
    let folded = texts.iter().map(|t| fold(t)).collect::<Vec<_>>().join("\u{1}");
    let bare = texts.iter().map(|t| plain(t)).collect::<Vec<_>>().join("\u{1}");
    if bare == folded {
        folded
    } else {
        format!("{folded}\u{1}{bare}")
    }
}

/// What was probably meant where the words as typed are found nowhere: those
/// not there given the ones closest to them, such that all stand in one of
/// the `lines` ([`line`], [`stored`]) — „childen of bodom" is „children of
/// bodom". `None` where nothing comes close.
pub fn meant(query: &str, lines: &[String]) -> Option<String> {
    let sought = Sought::new(query);
    if sought.signs || !sought.words.iter().any(|w| slips(w) > 0) {
        return None;
    }
    let typed: Vec<Vec<char>> = sought.words.iter().map(|w| w.chars().collect()).collect();
    let words = |line: &'_ str| line.split([' ', '\u{1}']).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let mut stands: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    for word in lines.iter().flat_map(|line| words(line)) {
        stands.entry(word).or_insert_with_key(|word| {
            let letters: Vec<char> = word.chars().collect();
            let far = |(at, one): (usize, &Vec<char>)| {
                let asked = &sought.words[at];
                if word.contains(asked.as_str()) {
                    return Some((at, 0));
                }
                apart(one, &letters, slips(asked), at + 1 == typed.len()).map(|off| (at, off))
            };
            typed.iter().enumerate().filter_map(far).collect()
        });
    }
    let mut said: HashMap<String, (usize, usize, usize)> = HashMap::new();
    for (number, line) in lines.iter().enumerate() {
        let mut best: Vec<Option<(String, usize)>> = vec![None; typed.len()];
        for word in words(line) {
            for &(at, off) in stands.get(&word).into_iter().flatten() {
                if best[at].as_ref().is_none_or(|(_, before)| off < *before) {
                    best[at] = Some((if off == 0 { sought.words[at].clone() } else { word.clone() }, off));
                }
            }
        }
        let Some(best) = best.into_iter().collect::<Option<Vec<_>>>() else { continue };
        let off = best.iter().map(|(_, off)| off).sum();
        let all = best.into_iter().map(|(word, _)| word).collect::<Vec<_>>().join(" ");
        said.entry(all).or_insert((off, 0, number)).1 += 1;
    }
    let (words, (off, ..)) = said.into_iter().min_by_key(|(_, (off, times, first))| (*off, std::cmp::Reverse(*times), *first))?;
    (off > 0).then_some(words)
}

/// A name, or several that belong together, as [`meant`] looks through it.
pub fn line(texts: &[&str]) -> String {
    plain(&texts.join(" "))
}

/// How many slips a typed word may hold: none where it is short, as any short
/// word is close to many others, and none in a number.
fn slips(word: &str) -> usize {
    if word.chars().any(char::is_numeric) {
        return 0;
    }
    match word.chars().count() {
        0..=4 => 0,
        5..=7 => 1,
        _ => 2,
    }
}

/// How far a typed word is from one there is: twice the letters left out,
/// added, changed or swapped with the next; one more where it is only its
/// beginning, for the word still being typed (`begun`). `None` past `most`
/// letters.
fn apart(typed: &[char], word: &[char], most: usize, begun: bool) -> Option<usize> {
    if most == 0 || word.len() + most < typed.len() || !begun && word.len() > typed.len() + most {
        return None;
    }
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=word.len()).collect();
    for i in 1..=typed.len() {
        let mut now = vec![i; word.len() + 1];
        for j in 1..=word.len() {
            let changed = last[j - 1] + usize::from(typed[i - 1] != word[j - 1]);
            now[j] = changed.min(last[j] + 1).min(now[j - 1] + 1);
            if i > 1 && j > 1 && typed[i - 1] == word[j - 2] && typed[i - 2] == word[j - 1] {
                now[j] = now[j].min(before[j - 2] + 1);
            }
        }
        if now.iter().all(|&off| off > most) {
            return None;
        }
        before = std::mem::replace(&mut last, now);
    }
    if last[word.len()] <= most {
        return Some(last[word.len()] * 2);
    }
    let part = last.into_iter().min().filter(|&part| begun && part <= most)?;
    Some(part * 2 + 1)
}

/// Letters, figures and spaces: small, without the marks over letters, the
/// letters that carry their mark inside spelled out as [`fold`] does.
fn plain(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::with_capacity(text.len());
    for c in text
        .nfkd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .flat_map(char::to_lowercase)
    {
        match c {
            'ß' => out.push_str("ss"),
            'ø' => out.push('o'),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'đ' | 'ð' => out.push('d'),
            'ł' => out.push('l'),
            'þ' => out.push_str("th"),
            c if c.is_alphanumeric() => out.push(c),
            c if c.is_whitespace() => out.push(' '),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finds(query: &str, texts: &[&str]) -> bool {
        Sought::new(query).is_in(texts)
    }

    #[test]
    fn each_word_anywhere() {
        let track = ["In Your Face", "Children of Bodom", "Are You Dead Yet?"];
        assert!(finds("children in your face", &track));
        assert!(finds("Children of Bodom - In your Face", &track));
        assert!(finds("face dead yet", &track));
        assert!(!finds("children in your head", &track));
        assert!(finds("", &track));
    }

    #[test]
    fn signs_do_not_count() {
        for (query, name) in [
            ("acdc", "AC/DC"), ("ac/dc", "AC/DC"), ("ac dc", "AC/DC"), ("dont stop", "Don't Stop"), ("don’t stop", "Don't Stop"),
            ("jay z", "Jay-Z"), ("rem", "R.E.M."), ("simon and garfunkel", "Simon & Garfunkel"),
            ("kruder und dorfmeister", "Kruder & Dorfmeister"), ("the beatles", "Beatles"), ("the the", "The The"),
            ("bjork", "Björk"), ("mo", "MØ"), ("!!!", "!!!"), ("坂本", "坂本龍一"), ("fire", "ﬁre"),
        ] {
            assert!(finds(query, &[name]), "{query} → {name}");
        }
        assert!(!finds("!!!", &["Wow!"]));
        assert!(!finds("a-ha", &["A Hard Day"]));
    }

    /// A slip is forgiven where the words as typed are found nowhere: the same
    /// cases as in kessler ios.
    #[test]
    fn meant_with_a_slip() {
        let mut lines: Vec<String> = [
            ["In Your Face", "Children of Bodom", "Are You Dead Yet?"], ["Needled 24/7", "Children of Bodom", "Hate Crew Deathroll"],
            ["Pike 7", "Buckethead", "Pike 7"], ["Jóga", "Björk", "Homogenic"], ["Back to Black", "Amy Winehouse", "Back to Black"],
            ["Child in Time", "Deep Purple", "In Rock"],
        ].iter().map(|texts| line(texts)).collect();
        lines.push(stored(&["Thunderstruck", "AC/DC", "The Razors Edge"]));
        for (typed, wanted) in [
            ("childen of bodom", Some("children of bodom")), ("childen in your face", Some("children in your face")),
            ("bukcethead pike", Some("buckethead pike")), ("bukceth", Some("buckethead")), ("bjrok", Some("bjork")),
            ("whinehouse", Some("winehouse")), ("thunderstuck", Some("thunderstruck")), ("deep puprle", Some("deep purple")),
            ("children homogenci", None),
            ("children of bodom", None), ("bach", None), ("pike 9", None), ("autechre", None), ("!!!", None), ("", None),
        ] {
            assert_eq!(meant(typed, &lines).as_deref(), wanted, "{typed}");
        }
        let close: Vec<String> = ["masse", "mosse", "mosse live"].map(String::from).to_vec();
        assert_eq!(meant("messe", &close).as_deref(), Some("mosse"));
        assert_eq!(meant("childen", &[]), None);
    }

    /// The database looks through one text where the others look through
    /// several: both have to find the same.
    #[test]
    fn the_stored_text_answers_alike() {
        let texts = ["Don't Stop", "!!!", "", "AC/DC live"];
        let stored = stored(&texts);
        for query in ["dont", "don’t stop", "!!!", "acdc", "live dont", "?", "stopacdc"] {
            let sought = Sought::new(query);
            let there = sought.words().iter().all(|w| stored.contains(w.as_str()));
            assert_eq!(there, sought.is_in(&texts), "{query}");
        }
        assert_eq!(super::stored(&["Xtal", "Aphex Twin"]), "xtal\u{1}aphex twin");
    }
}
