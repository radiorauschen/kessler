//! What an artist does, in the window's words: „pianistin", „komponist".
//!
//! Wikidata lists many occupations for one person — actor, poet, television
//! actor. Of these only the ones of music are said, told by their number
//! there, and each in one word however finely it is parted: a jazz guitarist
//! is a guitarist.

use crate::lang::{in_lang, Lang};

/// One occupation: the numbers it goes by at Wikidata, and its words.
#[derive(Debug, PartialEq, Eq)]
struct Job {
    items: &'static [&'static str],
    /// In German as it stands for a man; also the phrase's key.
    word: &'static str,
    female: &'static str,
    /// What they play or sing says more than that they also compose, and
    /// anything more than „musiker".
    rank: u8,
}

const fn job(items: &'static [&'static str], word: &'static str, female: &'static str, rank: u8) -> Job {
    Job { items, word, female, rank }
}

const KNOWN: &[Job] = &[
    job(&["Q177220", "Q2643890", "Q66314404"], "sänger", "sängerin", 0),
    job(&["Q2865819"], "opernsänger", "opernsängerin", 0),
    job(&["Q13391399"], "chansonnier", "chansonnière", 0),
    job(&["Q488205"], "singer-songwriter", "singer-songwriterin", 0),
    job(&["Q2252262"], "rapper", "rapperin", 0),
    job(&["Q486748", "Q61947380", "Q61996187"], "pianist", "pianistin", 0),
    job(&["Q1075651"], "keyboarder", "keyboarderin", 0),
    job(&["Q11308619"], "synthesizerspieler", "synthesizerspielerin", 0),
    job(&["Q765778"], "organist", "organistin", 0),
    job(&["Q5371902"], "cembalist", "cembalistin", 0),
    job(&["Q1863064"], "akkordeonist", "akkordeonistin", 0),
    job(&["Q855091", "Q6168364", "Q24067349"], "gitarrist", "gitarristin", 0),
    job(&["Q584301", "Q12360214", "Q64353861"], "bassist", "bassistin", 0),
    job(&["Q9648008"], "banjospieler", "banjospielerin", 0),
    job(&["Q21166956"], "lautenist", "lautenistin", 0),
    job(&["Q19723482"], "mandolinist", "mandolinistin", 0),
    job(&["Q47456580"], "oudspieler", "oudspielerin", 0),
    job(&["Q51679083"], "sitarspieler", "sitarspielerin", 0),
    job(&["Q3127709"], "harfenist", "harfenistin", 0),
    job(&["Q386854", "Q61946839"], "schlagzeuger", "schlagzeugerin", 0),
    job(&["Q4351403"], "perkussionist", "perkussionistin", 0),
    job(&["Q21855974"], "vibraphonist", "vibraphonistin", 0),
    job(&["Q12377274", "Q61947786"], "trompeter", "trompeterin", 0),
    job(&["Q544972"], "posaunist", "posaunistin", 0),
    job(&["Q19729565"], "hornist", "hornistin", 0),
    job(&["Q12800682", "Q64355059"], "saxophonist", "saxophonistin", 0),
    job(&["Q118865"], "klarinettist", "klarinettistin", 0),
    job(&["Q12902372", "Q118397797"], "flötist", "flötistin", 0),
    job(&["Q3074722"], "blockflötist", "blockflötistin", 0),
    job(&["Q16003954"], "oboist", "oboistin", 0),
    job(&["Q12310971"], "fagottist", "fagottistin", 0),
    job(&["Q1259917"], "geiger", "geigerin", 0),
    job(&["Q899758"], "bratschist", "bratschistin", 0),
    job(&["Q13219637"], "cellist", "cellistin", 0),
    job(&["Q19760296"], "gambist", "gambistin", 0),
    job(&["Q36834", "Q1415090"], "komponist", "komponistin", 1),
    job(&["Q158852"], "dirigent", "dirigentin", 1),
    job(&["Q183945", "Q3922505", "Q4087517"], "musikproduzent", "musikproduzentin", 1),
    job(&["Q130857", "Q10816969"], "dj", "dj", 1),
    job(&["Q1327329"], "multiinstrumentalist", "multiinstrumentalistin", 1),
    job(&["Q753110"], "songschreiber", "songschreiberin", 1),
    job(&["Q15981151"], "jazzmusiker", "jazzmusikerin", 2),
    job(&["Q639669", "Q5358395"], "musiker", "musikerin", 3),
];

/// How many are said at most, as the source lists them.
const MOST_SAID: usize = 2;

/// Before there were records a composer is known for that, whatever else
/// they played.
const RECORDS_BEGAN: i32 = 1900;

/// Which of these occupations are said of someone born in `born`.
fn chosen(items: &[String], born: Option<i32>) -> Vec<&'static Job> {
    let mut jobs: Vec<&'static Job> = Vec::new();
    for item in items {
        if let Some(job) = KNOWN.iter().find(|j| j.items.contains(&item.as_str())) {
            if !jobs.contains(&job) {
                jobs.push(job);
            }
        }
    }
    let has = |jobs: &[&Job], word: &str| jobs.iter().any(|j| j.word == word);
    if has(&jobs, "opernsänger") {
        jobs.retain(|j| j.word != "sänger");
    }
    if has(&jobs, "sänger") || has(&jobs, "opernsänger") {
        jobs.retain(|j| j.word != "singer-songwriter");
    }
    let Some(best) = jobs.iter().map(|j| j.rank).min() else { return Vec::new() };
    let composer = jobs.iter().copied().find(|j| j.word == "komponist");
    let mut said: Vec<&'static Job> = jobs.into_iter().filter(|j| j.rank == best).collect();
    if let Some(composer) = composer.filter(|_| born.is_some_and(|b| b < RECORDS_BEGAN)) {
        said.retain(|j| *j != composer);
        said.insert(0, composer);
    }
    said.truncate(MOST_SAID);
    said
}

/// The words for these occupations in `lang`. Only German has a form for
/// each: `form` is `f`, `m`, or empty where the source names neither —
/// „pianist:in".
pub fn said(items: &[String], form: &str, born: Option<i32>, lang: Lang) -> Vec<String> {
    chosen(items, born)
        .into_iter()
        .map(|job| match (lang, form) {
            (Lang::De, "f") => job.female.to_string(),
            (Lang::De, "m") => job.word.to_string(),
            (Lang::De, _) if job.female.strip_prefix(job.word) == Some("in") => format!("{}:in", job.word),
            _ => in_lang(lang, job.word).to_string(),
        })
        .collect()
}

/// How Wikidata says someone is addressed: `f` or `m`, else nothing.
pub fn form(item: &str) -> &'static str {
    match item {
        "Q6581072" | "Q1052281" => "f",
        "Q6581097" | "Q2449503" => "m",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn de(items: &[&str], form: &str, born: Option<i32>) -> String {
        let items: Vec<String> = items.iter().map(|i| i.to_string()).collect();
        said(&items, form, born, Lang::De).join(", ")
    }

    #[test]
    fn what_they_do_is_said_in_a_word_or_two() {
        assert_eq!(de(&["Q36834", "Q486748"], "f", Some(1990)), "pianistin");
        assert_eq!(de(&["Q36834"], "", None), "komponist:in");
        assert_eq!(de(&["Q130857"], "", None), "dj");
        assert_eq!(de(&["Q33999", "Q177220", "Q2865819"], "m", Some(1960)), "opernsänger");
        assert_eq!(de(&["Q488205", "Q177220", "Q639669"], "f", Some(1980)), "sängerin");
        assert_eq!(de(&["Q486748", "Q36834", "Q765778"], "m", Some(1685)), "komponist, pianist");
        assert_eq!(de(&["Q33999"], "m", None), "");
    }

    #[test]
    fn every_job_has_its_words_and_no_number_is_given_twice() {
        let mut seen = std::collections::HashSet::new();
        for job in KNOWN {
            for item in job.items {
                assert!(seen.insert(item), "{item}");
            }
            assert!(crate::lang::english(job.word).is_some(), "english: {}", job.word);
            assert!(crate::lang::japanese(job.word).is_some(), "japanese: {}", job.word);
        }
        let items = vec!["Q1259917".to_string()];
        assert_eq!(said(&items, "f", None, Lang::En), ["violinist"]);
        assert_eq!(said(&items, "f", None, Lang::Ja), ["ヴァイオリニスト"]);
    }
}
