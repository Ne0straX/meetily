use std::collections::HashMap;

use serde::Serialize;
use whatlang::{detect, Lang};

use super::processor::{language_name_from_code, HINGLISH_CODE};

const MIN_MEANINGFUL_CHARS: usize = 20;
const MIN_RELIABLE_CONFIDENCE: f64 = 0.25;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryLanguageDetectionReason {
    Detected,
    Tie,
    LowConfidence,
    Unsupported,
    Empty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SummaryLanguageDetection {
    pub language: Option<String>,
    pub reason: SummaryLanguageDetectionReason,
}

pub(crate) fn detect_summary_language(transcript_texts: &[String]) -> SummaryLanguageDetection {
    let mut weights: HashMap<&'static str, usize> = HashMap::new();
    let mut saw_meaningful_text = false;
    let mut saw_low_confidence = false;
    let mut saw_unsupported = false;

    for text in transcript_texts {
        let cleaned = text.trim();
        let meaningful_chars = meaningful_char_count(cleaned);
        if meaningful_chars < MIN_MEANINGFUL_CHARS {
            continue;
        }
        saw_meaningful_text = true;

        // Hindi written in Roman script looks like Italian to whatlang, so it is recognised here.
        if is_romanized_hindi(cleaned) {
            *weights.entry(HINGLISH_CODE).or_insert(0) += meaningful_chars;
            continue;
        }

        let Some(info) = detect(cleaned) else {
            saw_low_confidence = true;
            continue;
        };

        if !info.is_reliable() && info.confidence() < MIN_RELIABLE_CONFIDENCE {
            saw_low_confidence = true;
            continue;
        }

        let Some(code) = summary_code_from_whatlang(info.lang()) else {
            saw_unsupported = true;
            continue;
        };
        if language_name_from_code(code).is_none() {
            saw_unsupported = true;
            continue;
        }

        *weights.entry(code).or_insert(0) += meaningful_chars;
    }

    if weights.is_empty() {
        return SummaryLanguageDetection {
            language: None,
            reason: if !saw_meaningful_text {
                SummaryLanguageDetectionReason::Empty
            } else if saw_low_confidence {
                SummaryLanguageDetectionReason::LowConfidence
            } else if saw_unsupported {
                SummaryLanguageDetectionReason::Unsupported
            } else {
                SummaryLanguageDetectionReason::LowConfidence
            },
        };
    }

    summarize_weighted_detection(weights)
}

fn summarize_weighted_detection(
    weights: HashMap<&'static str, usize>,
) -> SummaryLanguageDetection {
    let mut best: Option<(&'static str, usize)> = None;
    let mut tied = false;

    for (code, weight) in weights {
        match best {
            None => {
                best = Some((code, weight));
                tied = false;
            }
            Some((_, best_weight)) if weight > best_weight => {
                best = Some((code, weight));
                tied = false;
            }
            Some((_, best_weight)) if weight == best_weight => {
                tied = true;
            }
            _ => {}
        }
    }

    if tied {
        SummaryLanguageDetection {
            language: None,
            reason: SummaryLanguageDetectionReason::Tie,
        }
    } else {
        SummaryLanguageDetection {
            language: best.map(|(code, _)| code.to_string()),
            reason: SummaryLanguageDetectionReason::Detected,
        }
    }
}

/// Common Hindi words as they are written in Roman script. Words that are also everyday Italian,
/// Spanish or Portuguese ("se", "ne", "me", "to", "na", "a") are left out.
const ROMANIZED_HINDI_WORDS: &[&str] = &[
    "hai", "hain", "tha", "thi", "hoga", "hogi", "honge", "kya", "kyun", "kyunki", "kaise", "kab",
    "kahan", "nahi", "nahin", "haan", "aur", "lekin", "phir", "bhi", "abhi", "ab", "jab", "tab",
    "yah", "yeh", "woh", "wo", "ye", "ka", "ki", "ke", "ko", "mein", "main", "mujhe", "mera",
    "meri", "hum", "humko", "aap", "aapke", "aapka", "aapko", "tum", "tumhe", "apne", "apna",
    "apni", "isko", "usko", "iska", "uska", "liye", "wala", "wali", "kar", "karo", "karna",
    "karke", "kiya", "karoonga", "karunga", "karenge", "raha", "rahi", "rahe", "gaya", "gayi",
    "chahiye", "chaahie", "thik", "theek", "accha", "achha", "acha", "matlab", "kuch", "bahut",
    "baat", "chuka", "chuki", "sakte", "sakta", "dekho", "suno", "bolo", "batao", "hota", "hoti",
    "hote", "haal",
];

/// True when a Latin-script segment reads as Hindi: at least two different common Hindi words that
/// make up a fifth or more of its words.
fn is_romanized_hindi(text: &str) -> bool {
    if !text
        .chars()
        .filter(|c| c.is_alphabetic())
        .all(|c| c.is_ascii_alphabetic())
    {
        return false;
    }
    let words: Vec<String> = text
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_ascii_lowercase())
        .collect();
    let mut hindi: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|w| ROMANIZED_HINDI_WORDS.contains(w))
        .collect();
    let total_hindi = hindi.len();
    hindi.sort_unstable();
    hindi.dedup();
    hindi.len() >= 2 && total_hindi * 5 >= words.len()
}

fn meaningful_char_count(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphabetic()).count()
}

fn summary_code_from_whatlang(lang: Lang) -> Option<&'static str> {
    match lang {
        Lang::Eng => Some("en"),
        Lang::Cmn => Some("zh"),
        Lang::Deu => Some("de"),
        Lang::Spa => Some("es"),
        Lang::Rus => Some("ru"),
        Lang::Kor => Some("ko"),
        Lang::Fra => Some("fr"),
        Lang::Jpn => Some("ja"),
        Lang::Por => Some("pt"),
        Lang::Ita => Some("it"),
        Lang::Nld => Some("nl"),
        Lang::Pol => Some("pl"),
        Lang::Ara => Some("ar"),
        Lang::Hin => Some("hi"),
        Lang::Tam => Some("ta"),
        Lang::Tur => Some("tr"),
        Lang::Vie => Some("vi"),
        Lang::Tha => Some("th"),
        Lang::Ind => Some("id"),
        Lang::Swe => Some("sv"),
        Lang::Ces => Some("cs"),
        Lang::Dan => Some("da"),
        Lang::Fin => Some("fi"),
        Lang::Ell => Some("el"),
        Lang::Heb => Some("he"),
        Lang::Hun => Some("hu"),
        Lang::Nob => Some("no"),
        Lang::Ron => Some("ro"),
        Lang::Ukr => Some("uk"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn transcript_summary_language_detects_english() {
        let texts = strings(&[
            "The team reviewed the roadmap, discussed release blockers, and agreed on the next engineering milestones.",
        ]);

        assert_eq!(detect_summary_language(&texts).language, Some("en".to_string()));
    }

    #[test]
    fn transcript_summary_language_detects_chinese() {
        let texts = strings(&[
            "团队讨论了产品路线图、发布风险以及下一阶段的工程计划，并确认了后续负责人。",
        ]);

        assert_eq!(detect_summary_language(&texts).language, Some("zh".to_string()));
    }

    #[test]
    fn transcript_summary_language_uses_weighted_dominant_language() {
        let texts = strings(&[
            "团队讨论了产品路线图、发布风险以及下一阶段的工程计划，并确认了后续负责人。",
            "The team spent most of the meeting reviewing launch risks, customer feedback, engineering follow-ups, staffing constraints, and the next release timeline.",
            "The group also assigned owners for documentation, QA verification, support readiness, and deployment communications.",
        ]);

        assert_eq!(detect_summary_language(&texts).language, Some("en".to_string()));
    }

    #[test]
    fn transcript_summary_language_detects_hinglish_when_it_dominates() {
        let texts = strings(&[
            "Thik hai, chalo agenda dekhte hain.",
            "Okay, let us go through the agenda quickly.",
            "Mujhe lagta hai ki testing abhi baaki hai aur woh pehle karni chahiye.",
            "Haan, release ki date kya hai, kisi ko pata hai? Main report bhej dunga.",
        ]);

        assert_eq!(
            detect_summary_language(&texts).language,
            Some(HINGLISH_CODE.to_string())
        );
        assert!(language_name_from_code(HINGLISH_CODE)
            .unwrap()
            .starts_with("Hinglish"));
    }

    #[test]
    fn transcript_summary_language_keeps_english_when_hinglish_is_a_minority() {
        let texts = strings(&[
            "Theek hai, ab design review shuru karte hain.",
            "The team spent most of the meeting reviewing launch risks, customer feedback, engineering follow-ups, staffing constraints, and the next release timeline.",
        ]);

        assert_eq!(detect_summary_language(&texts).language, Some("en".to_string()));
    }

    #[test]
    fn transcript_summary_language_still_detects_italian() {
        let texts = strings(&[
            "Il team ha esaminato la tabella di marcia, discusso i rischi del rilascio e concordato le prossime tappe.",
            "Hai fatto un ottimo lavoro con la documentazione e con i test di verifica della qualità.",
        ]);

        assert_eq!(detect_summary_language(&texts).language, Some("it".to_string()));
    }

    #[test]
    fn romanized_hindi_needs_several_hindi_words() {
        assert!(is_romanized_hindi(
            "Aap kal meeting mein aa rahe ho kya?"
        ));
        assert!(!is_romanized_hindi("Hai fatto un ottimo lavoro oggi"));
        assert!(!is_romanized_hindi(
            "The main point of the meeting was the release plan"
        ));
        assert!(!is_romanized_hindi("क्या हाल है आपके"));
    }

    #[test]
    fn transcript_summary_language_reports_tie_reason() {
        let result = summarize_weighted_detection(HashMap::from([("en", 40), ("es", 40)]));

        assert_eq!(result.language, None);
        assert_eq!(result.reason, SummaryLanguageDetectionReason::Tie);
    }

    #[test]
    fn transcript_summary_language_returns_none_for_short_or_unsupported_text() {
        let texts = strings(&["ok", "12345", "..."]);

        assert_eq!(detect_summary_language(&texts).language, None);
    }

    #[test]
    fn transcript_summary_language_never_returns_unsupported_summary_code() {
        for lang in Lang::all() {
            if let Some(code) = summary_code_from_whatlang(*lang) {
                assert!(
                    language_name_from_code(code).is_some(),
                    "mapped unsupported summary language code {code}"
                );
            }
        }
    }
}
