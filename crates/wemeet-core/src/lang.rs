
/// Hasil deteksi untuk satu potongan audio.
#[derive(Debug, Clone, PartialEq)]
pub struct Detected {
    /// Kode bahasa Whisper, misalnya `id` atau `en`.
    pub code: String,
    pub confidence: f32,
}

pub const DEFAULT_CANDIDATES: &[&str] = &["id", "en"];

pub fn display_name(code: &str) -> &str {
    match code {
        "id" => "Indonesia",
        "en" => "Inggris",
        "ms" => "Melayu",
        "jv" => "Jawa",
        "su" => "Sunda",
        "ar" => "Arab",
        "zh" => "Mandarin",
        "ja" => "Jepang",
        "ko" => "Korea",
        "nl" => "Belanda",
        "de" => "Jerman",
        "fr" => "Prancis",
        "es" => "Spanyol",
        _ => code,
    }
}

pub fn pick<'a, I>(probs: I, candidates: &[&str]) -> Option<Detected>
where
    I: IntoIterator<Item = (&'a str, f32)>,
{
    let mut best: Option<(&str, f32)> = None;
    let mut total = 0.0_f32;
    for (code, p) in probs {
        if !candidates.is_empty() && !candidates.contains(&code) {
            continue;
        }
        let p = if p.is_finite() && p > 0.0 { p } else { 0.0 };
        total += p;
        if best.is_none_or(|(_, bp)| p > bp) {
            best = Some((code, p));
        }
    }
    let (code, p) = best?;
    let confidence = if total > 0.0 { p / total } else { 0.0 };
    Some(Detected { code: code.to_string(), confidence })
}

pub fn parse_candidates(s: &str) -> Vec<String> {
    s.split([',', ' ', ';'])
        .map(|x| x.trim().to_ascii_lowercase())
        .filter(|x| !x.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malay_is_ignored_when_not_a_candidate() {
        let probs = [("ms", 0.55), ("id", 0.35), ("en", 0.05)];
        let d = pick(probs, &["id", "en"]).unwrap();
        assert_eq!(d.code, "id");
        assert!((d.confidence - 0.35 / 0.40).abs() < 1e-5);
    }

    #[test]
    fn english_wins_when_it_is_most_likely() {
        let d = pick([("id", 0.1), ("en", 0.8)], &["id", "en"]).unwrap();
        assert_eq!(d.code, "en");
    }

    #[test]
    fn empty_candidates_means_any_language() {
        let d = pick([("ja", 0.7), ("id", 0.2)], &[]).unwrap();
        assert_eq!(d.code, "ja");
    }

    #[test]
    fn no_candidate_present() {
        assert!(pick([("ja", 0.7)], &["id"]).is_none());
    }

    #[test]
    fn parses_candidate_list() {
        assert_eq!(parse_candidates(" ID, en ;jv"), vec!["id", "en", "jv"]);
    }
}
