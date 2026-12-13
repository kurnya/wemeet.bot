
use super::chain::Failure;
use super::prompt::{COMMON_RULES, notes_for_part, build_document_merge, build_document_prompt, build_prompt, clean_document, parse_summary, Line, PromptInput, Summary};

pub trait Caller {
    fn call(&mut self, system: &str, user: &str, max_tokens: u32) -> Result<String, Failure>;
}

impl<F: FnMut(&str, &str, u32) -> Result<String, Failure>> Caller for F {
    fn call(&mut self, system: &str, user: &str, max_tokens: u32) -> Result<String, Failure> {
        self(system, user, max_tokens)
    }
}

pub const PART_TOKENS: u32 = 1_024;
pub const FINAL_TOKENS: u32 = 2_048;

pub trait Hooks {
    fn cached(&mut self, _key: u64) -> Option<String> {
        None
    }
    fn store(&mut self, _key: u64, _text: &str) {}
    fn progress(&mut self, _done: usize, _total: usize) {}
}

pub struct NoHooks;
impl Hooks for NoHooks {}

pub fn prompt_key(system: &str, user: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in system.bytes().chain([0u8]).chain(user.bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn merge_system(input: &PromptInput) -> String {
    let pu = input.purpose;
    let s = input.sections;
    let mut fields: Vec<&str> = Vec::new();
    if s.summary {
        fields.push(pu.summary_field());
    }
    if s.decisions {
        fields.push(pu.decisions_field());
    }
    if s.actions {
        if let Some(f) = pu.actions_field() {
            fields.push(f);
        }
    }
    if s.open_questions {
        fields.push(pu.questions_field());
    }
    format!(
        "Kamu menggabungkan beberapa ringkasan bagian dari satu {unit} menjadi satu ringkasan utuh. {role} \
Tulis SEMUA isi dalam bahasa Indonesia yang baku dan ringkas. Hapus pengulangan dan satukan butir yang sama; \
pertahankan nama orang, angka, tanggal, dan istilah teknis. Jangan menambah informasi baru. {common} \
Jawab hanya dengan satu objek JSON tanpa teks lain, dengan kunci:\n{fields}",
        unit = pu.unit(),
        role = pu.role(),
        common = COMMON_RULES,
        fields = fields.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n"),
    )
}

pub fn split_lines(lines: &[Line], max_chars: usize) -> Vec<Vec<Line>> {
    let soft = max_chars * 85 / 100;
    let mut parts: Vec<Vec<Line>> = Vec::new();
    let mut cur: Vec<Line> = Vec::new();
    let mut size = 0;
    for l in lines {
        let n = l.text.len() + 2;
        if let Some(prev) = cur.last() {
            let natural = prev.speaker != l.speaker || prev.text.trim_end().ends_with(['.', '?', '!', '…']);
            if size + n > max_chars || (size >= soft && natural) {
                parts.push(std::mem::take(&mut cur));
                size = 0;
            }
        }
        size += n;
        cur.push(l.clone());
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    parts
}

fn ask(caller: &mut impl Caller, system: &str, user: &str, max_tokens: u32) -> Result<Summary, Failure> {
    let text = caller.call(system, user, max_tokens)?;
    parse_summary(&text).map_err(|e| Failure::Invalid(format!("{e:#}")))
}

pub fn summarize(input: &PromptInput, max_chars: usize, caller: &mut impl Caller) -> Result<(Summary, usize), Failure> {
    summarize_with(input, max_chars, caller, &mut NoHooks)
}

pub fn summarize_with(input: &PromptInput, max_chars: usize, caller: &mut impl Caller, hooks: &mut impl Hooks) -> Result<(Summary, usize), Failure> {
    let whole = build_prompt(input);
    if whole.user.len() <= max_chars || input.lines.len() < 2 {
        hooks.progress(0, 1);
        return Ok((ask(caller, &whole.system, &whole.user, FINAL_TOKENS)?.limit(input.purpose), 1));
    }
    let groups = split_lines(input.lines, max_chars.saturating_sub(1_000).max(2_000));
    let n = groups.len();
    let mut parts = Vec::with_capacity(n);
    let mut sent = 0;
    for (i, g) in groups.iter().enumerate() {
        hooks.progress(i, n);
        let title = format!("{} (bagian {} dari {})", input.title, i + 1, n);
        let notes = notes_for_part(input.notes, g.first().map_or(0, |l| if i == 0 { 0 } else { l.start_ms }), groups.get(i + 1).and_then(|x| x.first()).map(|l| l.start_ms));
        let p = build_prompt(&PromptInput { title: &title, purpose: input.purpose, kind: input.kind, lines: g, notes: notes.as_deref(), sections: input.sections });
        let key = prompt_key(&p.system, &p.user);
        let part = match hooks.cached(key).and_then(|t| parse_summary(&t).ok()) {
            Some(s) => s,
            None => {
                let s = ask(caller, &p.system, &p.user, PART_TOKENS)?;
                sent += 1;
                hooks.store(key, &serde_json::to_string(&s).unwrap_or_default());
                s
            }
        };
        parts.push(part);
    }
    hooks.progress(n, n);
    let merged_input = serde_json::to_string(&parts).unwrap_or_default();
    let user = format!("Judul {}: {}\n\nRingkasan per bagian (berurutan):\n{merged_input}", input.purpose.unit(), input.title);
    if user.len() > max_chars {
        return Ok((concat(parts).limit(input.purpose), sent));
    }
    Ok((ask(caller, &merge_system(input), &user, FINAL_TOKENS)?.limit(input.purpose), sent + 1))
}

pub const DOC_TOKENS: u32 = 8_192;
pub const DOC_PART_TOKENS: u32 = 3_072;

fn ask_doc(caller: &mut impl Caller, system: &str, user: &str, max_tokens: u32) -> Result<String, Failure> {
    let text = caller.call(system, user, max_tokens)?;
    clean_document(&text).ok_or_else(|| Failure::Invalid("dokumen rangkuman kosong atau tidak berformat".into()))
}

pub fn document_with(input: &PromptInput, max_chars: usize, caller: &mut impl Caller, hooks: &mut impl Hooks) -> Result<(String, usize), Failure> {
    let whole = build_document_prompt(input, None);
    if whole.user.len() <= max_chars || input.lines.len() < 2 {
        hooks.progress(0, 1);
        return Ok((ask_doc(caller, &whole.system, &whole.user, DOC_TOKENS)?, 1));
    }
    let groups = split_lines(input.lines, max_chars.saturating_sub(1_500).max(2_000));
    let n = groups.len();
    let mut notes = Vec::with_capacity(n);
    let mut sent = 0;
    for (i, g) in groups.iter().enumerate() {
        hooks.progress(i, n);
        let part_notes = notes_for_part(input.notes, g.first().map_or(0, |l| if i == 0 { 0 } else { l.start_ms }), groups.get(i + 1).and_then(|x| x.first()).map(|l| l.start_ms));
        let p = build_document_prompt(&PromptInput { title: input.title, purpose: input.purpose, kind: input.kind, lines: g, notes: part_notes.as_deref(), sections: input.sections }, Some((i + 1, n)));
        let key = prompt_key(&p.system, &p.user);
        let text = match hooks.cached(key) {
            Some(t) => t,
            None => {
                let t = caller.call(&p.system, &p.user, DOC_PART_TOKENS)?;
                if t.trim().len() < 40 {
                    return Err(Failure::Invalid("catatan bagian kosong".into()));
                }
                sent += 1;
                hooks.store(key, &t);
                t
            }
        };
        notes.push(text);
    }
    hooks.progress(n, n);
    let merge = build_document_merge(input.title, input.kind, input.purpose, input.lines, &notes);
    if merge.user.len() > max_chars {
        let body = notes.iter().map(|t| t.trim()).collect::<Vec<_>>().join("\n\n");
        return Ok((format!("## Topik yang dibahas\n\n{body}"), sent));
    }
    Ok((ask_doc(caller, &merge.system, &merge.user, DOC_TOKENS)?, sent + 1))
}

fn concat(parts: Vec<Summary>) -> Summary {
    let mut out = Summary::default();
    let mut texts = Vec::new();
    for p in parts {
        if !p.ringkasan.is_empty() {
            texts.push(p.ringkasan);
        }
        out.keputusan.extend(p.keputusan);
        out.tindak_lanjut.extend(p.tindak_lanjut);
        out.pertanyaan_terbuka.extend(p.pertanyaan_terbuka);
    }
    out.ringkasan = texts.join(" ");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::summarize::prompt::{MeetingKind, Purpose, Sections};

    fn lines(n: usize) -> Vec<Line> {
        (0..n).map(|i| Line { start_ms: i as u64 * 5_000, speaker: None, text: format!("Kalimat nomor {i} tentang rencana rilis dan pengujian aplikasi."), lang: Some("id".into()) }).collect()
    }

    #[test]
    fn short_transcript_is_one_request() {
        let l = lines(5);
        let input = PromptInput { title: "Rapat", purpose: Purpose::Rapat, kind: MeetingKind::InPerson, lines: &l, notes: None, sections: Sections::default() };
        let mut calls = 0;
        let mut caller = |_: &str, _: &str, _: u32| {
            calls += 1;
            Ok(r#"{"ringkasan":"Satu.","keputusan":["A"]}"#.to_string())
        };
        let (s, n) = summarize(&input, 50_000, &mut caller).unwrap();
        assert_eq!((n, calls), (1, 1));
        assert_eq!(s.keputusan, vec!["A"]);
    }

    #[test]
    fn long_transcript_is_split_then_merged() {
        let l = lines(400);
        let input = PromptInput { title: "Rapat panjang", purpose: Purpose::Rapat, kind: MeetingKind::Online, lines: &l, notes: Some("catatan"), sections: Sections::default() };
        let mut users: Vec<String> = Vec::new();
        let mut caller = |sys: &str, user: &str, _: u32| {
            users.push(user.to_string());
            if sys.starts_with("Kamu menggabungkan") {
                Ok(r#"{"ringkasan":"Gabungan.","keputusan":["A","B"]}"#.to_string())
            } else {
                Ok(r#"{"ringkasan":"Bagian.","keputusan":["A"]}"#.to_string())
            }
        };
        let (s, n) = summarize(&input, 10_000, &mut caller).unwrap();
        assert!(n >= 4, "permintaan {n}");
        assert!(users.iter().all(|u| u.len() <= 10_000), "ada permintaan terlalu panjang");
        assert!(users[0].contains("bagian 1 dari"));
        assert!(users.iter().filter(|u| u.contains("catatan")).count() == 1);
        assert_eq!(s.ringkasan, "Gabungan.");
    }

    #[test]
    fn retry_resumes_from_cached_parts() {
        use std::collections::HashMap;
        struct Mem(HashMap<u64, String>);
        impl Hooks for Mem {
            fn cached(&mut self, k: u64) -> Option<String> {
                self.0.get(&k).cloned()
            }
            fn store(&mut self, k: u64, s: &str) {
                self.0.insert(k, s.to_string());
            }
        }
        let l = lines(400);
        let input = PromptInput { title: "R", purpose: Purpose::Rapat, kind: MeetingKind::InPerson, lines: &l, notes: None, sections: Sections::default() };
        let mut mem = Mem(HashMap::new());
        let mut calls = 0;
        let mut first = |_: &str, _: &str, _: u32| {
            calls += 1;
            if calls == 3 { Err(Failure::RateLimited { retry_after: Some(60) }) } else { Ok(r#"{"ringkasan":"B."}"#.to_string()) }
        };
        assert!(summarize_with(&input, 10_000, &mut first, &mut mem).is_err());
        assert_eq!(mem.0.len(), 2);
        let mut again = |_: &str, _: &str, _: u32| Ok(r#"{"ringkasan":"B."}"#.to_string());
        let (_, sent) = summarize_with(&input, 10_000, &mut again, &mut mem).unwrap();
        let total_parts = split_lines(&l, 9_000).len();
        assert_eq!(sent, total_parts - 2 + 1);
    }

    #[test]
    fn long_document_is_noted_per_part_then_composed() {
        let l = lines(400);
        let input = PromptInput { title: "Rapat panjang", purpose: Purpose::Rapat, kind: MeetingKind::InPerson, lines: &l, notes: None, sections: Sections::default() };
        let mut systems = Vec::new();
        let mut caller = |sys: &str, _: &str, max: u32| {
            systems.push((sys.to_string(), max));
            if sys.starts_with("Kamu menyusun") {
                Ok("## Gambaran umum\nRapat membahas rencana rilis dan pengujian aplikasi secara rinci.\n\n## Topik yang dibahas\n### Rilis".to_string())
            } else {
                Ok("### Rilis\n- Dibahas jadwal rilis dan pengujian.".to_string())
            }
        };
        let (doc, sent) = document_with(&input, 10_000, &mut caller, &mut NoHooks).unwrap();
        assert!(doc.starts_with("## Gambaran umum"));
        assert_eq!(sent, systems.len());
        assert!(systems[0].0.contains("bagian 1 dari") && systems[0].1 == DOC_PART_TOKENS);
        assert_eq!(systems.last().unwrap().1, DOC_TOKENS);
    }

    #[test]
    fn unreadable_answer_is_invalid_failure() {
        let l = lines(3);
        let input = PromptInput { title: "R", purpose: Purpose::Rapat, kind: MeetingKind::InPerson, lines: &l, notes: None, sections: Sections::default() };
        let mut caller = |_: &str, _: &str, _: u32| Ok("maaf".to_string());
        assert!(matches!(summarize(&input, 50_000, &mut caller), Err(Failure::Invalid(_))));
    }

    #[test]
    fn merge_prompt_follows_purpose() {
        let l = lines(2);
        let mk = |purpose| PromptInput { title: "t", purpose, kind: MeetingKind::Online, lines: &l, notes: None, sections: Sections::default() };
        let seminar = merge_system(&mk(Purpose::Seminar));
        assert!(seminar.contains("satu seminar") && seminar.contains("Seminar ini") && !seminar.contains("notulen"));
        let rapat = merge_system(&mk(Purpose::Rapat));
        assert!(rapat.contains("satu rapat") && rapat.contains("tindak_lanjut"));
    }
}
