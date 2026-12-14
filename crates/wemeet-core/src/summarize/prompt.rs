
use std::collections::BTreeSet;

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};

use crate::lang::display_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sections {
    pub summary: bool,
    pub decisions: bool,
    pub actions: bool,
    pub open_questions: bool,
}

impl Default for Sections {
    fn default() -> Self {
        Self { summary: true, decisions: true, actions: true, open_questions: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeetingKind {
    Online,
    InPerson,
}

/// Satu potongan transkrip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub start_ms: u64,
    pub speaker: Option<String>,
    pub text: String,
    /// Bahasa yang terdeteksi untuk potongan ini.
    pub lang: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    #[default]
    Rapat,
    Belajar,
    Seminar,
    Wawancara,
    Umum,
}

impl Purpose {
    pub fn parse(s: &str) -> Self {
        match s.trim() {
            "belajar" => Self::Belajar,
            "seminar" => Self::Seminar,
            "wawancara" => Self::Wawancara,
            "umum" => Self::Umum,
            _ => Self::Rapat,
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Rapat => "rapat",
            Self::Belajar => "materi",
            Self::Seminar => "seminar",
            Self::Wawancara => "wawancara",
            Self::Umum => "rekaman",
        }
    }

    pub(super) fn role(self) -> &'static str {
        match self {
            Self::Rapat => "Kamu menulis notulen rapat.",
            Self::Belajar => "Kamu membuat catatan belajar dari sebuah video atau kuliah untuk seorang pelajar. Tujuannya agar materi mudah dipahami dan diulang.",
            Self::Seminar => "Kamu membuat catatan seminar atau webinar untuk pesertanya, supaya isi acara bisa dibaca ulang dengan cepat.",
            Self::Wawancara => "Kamu merangkum sebuah wawancara atau podcast: siapa mengatakan apa tentang tema apa.",
            Self::Umum => "Kamu merangkum sebuah rekaman suara.",
        }
    }

    pub(super) fn summary_field(self) -> &'static str {
        match self {
            Self::Rapat => r#""ringkasan": string, 2 sampai 5 kalimat: apa yang dibahas dan hasil utamanya"#,
            Self::Belajar => r#""ringkasan": string, 3 sampai 5 kalimat: inti materi yang harus dipahami; mulai dengan "Materi ini" dan jangan menulis kata "rapat""#,
            Self::Seminar => r#""ringkasan": string, 3 sampai 5 kalimat: topik acara, nama pembicara bila disebut, dan pesan utamanya; mulai dengan "Seminar ini" (atau "Acara ini") dan jangan menulis kata "rapat""#,
            Self::Wawancara => r#""ringkasan": string, 3 sampai 5 kalimat: tema dan sikap utama narasumber; jangan menulis kata "rapat""#,
            Self::Umum => r#""ringkasan": string, 3 sampai 5 kalimat; jangan menulis kata "rapat""#,
        }
    }

    pub(super) fn decisions_field(self) -> &'static str {
        match self {
            Self::Rapat => r#""keputusan": [string], hanya keputusan yang benar-benar disepakati; kosong bila tidak ada"#,
            Self::Belajar => r#""keputusan": [string], 4 sampai 8 poin penting yang perlu diingat, tiap poin satu gagasan lengkap"#,
            Self::Seminar => r#""keputusan": [string], 4 sampai 8 poin penting dari acara, tiap poin satu gagasan lengkap"#,
            Self::Wawancara => r#""keputusan": [string], 3 sampai 7 pernyataan kunci narasumber, ditulis sebagai parafrasa tanpa tanda kutip dan tidak semuanya dimulai dengan kata yang sama; sebut nama pembicara hanya bila namanya disebut di percakapan"#,
            Self::Umum => r#""keputusan": [string], 3 sampai 7 poin penting"#,
        }
    }

    pub(super) fn actions_field(self) -> Option<&'static str> {
        match self {
            Self::Rapat => Some(r#""tindak_lanjut": [{"tugas": string, "pemilik": string atau null, "tenggat": "YYYY-MM-DD" atau null}], hanya tugas yang benar-benar disebut; kosong bila tidak ada"#),
            Self::Seminar => Some(r#""tindak_lanjut": [{"tugas": string, "pemilik": null, "tenggat": null}], hanya langkah berikutnya, bacaan, atau tautan yang disarankan pembicara secara eksplisit (paling banyak 5); jangan mengubah topik pembahasan menjadi langkah; kosong bila tidak ada"#),
            _ => None,
        }
    }

    pub(super) fn questions_field(self) -> &'static str {
        match self {
            Self::Rapat | Self::Seminar | Self::Umum => r#""pertanyaan_terbuka": [string], paling banyak 5, hanya hal yang benar-benar belum terjawab di rekaman; bukan pertanyaan retoris dan bukan yang sudah dibahas"#,
            Self::Belajar => r#""pertanyaan_terbuka": [string], 4 sampai 6 pertanyaan latihan untuk menguji pemahaman materi, dari yang mudah ke yang menuntut penalaran"#,
            Self::Wawancara => r#""pertanyaan_terbuka": [string], paling banyak 5, hanya pertanyaan yang memang diajukan di rekaman tetapi belum dijawab; jangan menambah pertanyaan riset sendiri"#,
        }
    }

    /// Susunan dokumen Rangkuman lengkap.
    pub fn layout(self) -> String {
        let end = "Bila sebuah bagian tidak ada isinya, tulis \"Tidak ada.\" di bawah judulnya. Jangan menulis judul dokumen (#) dan jangan menulis cap waktu. Jawab hanya dengan isi Markdown, tanpa pengantar dan tanpa blok kode.";
        let body = match self {
            Self::Rapat => "## Gambaran umum\n(satu atau dua paragraf: tujuan rapat, apa yang dibahas, dan hasil utamanya)\n\
## Topik yang dibahas\n(setiap topik sebagai ### subjudul, urut sesuai alur pembahasan; di bawahnya 2 sampai 6 poin singkat yang langsung ke isi: apa yang dikatakan, pendapat tiap pihak, angka atau data penting. Jangan memakai label seperti \"Pembahasan:\" atau \"Data dan Angka:\" dan jangan membuat poin bersarang)\n\
## Poin penting\n(paling banyak 7 hal yang paling perlu diingat)\n\
## Keputusan\n## Tindak lanjut\n(format: - tugas — pemilik, tenggat; tulis \"belum ditentukan\" bila tidak disebut)\n## Pertanyaan terbuka\n(paling banyak 5)\n",
            Self::Belajar => "## Inti materi\n(3 sampai 5 kalimat yang menjelaskan apa yang dipelajari dan mengapa penting)\n\
## Peta materi\n(setiap bagian materi sebagai ### subjudul menurut urutan penjelasan; di bawahnya poin-poin penjelasan yang runtut. Istilah penting ditulis **tebal** saat pertama muncul)\n\
## Istilah dan konsep\n(daftar - **istilah**: arti dalam satu kalimat)\n\
## Contoh, rumus, dan langkah\n(contoh, rumus, atau urutan langkah yang disebut, ditulis jelas satu per satu)\n\
## Soal latihan\n(5 sampai 8 pertanyaan dari yang mudah ke yang sulit; setiap pertanyaan diikuti baris \"Jawaban: ...\" singkat)\n\
## Ringkasan akhir\n(3 sampai 5 poin yang wajib diingat)\n",
            Self::Seminar => "## Gambaran umum\n(topik acara, pembicara bila disebut, dan pesan utamanya)\n\
## Pesan utama\n(3 sampai 5 poin)\n\
## Isi pemaparan\n(setiap topik atau sesi sebagai ### subjudul, urut sesuai alur; di bawahnya poin-poin singkat)\n\
## Angka dan data penting\n(angka, tanggal, nama, atau istilah yang layak dicatat)\n\
## Tanya jawab\n(setiap pertanyaan peserta dan jawabannya secara singkat)\n\
## Langkah berikutnya\n(bacaan, tindakan, atau tautan yang disarankan)\n",
            Self::Wawancara => "## Gambaran umum\n(siapa yang berbicara, tema, dan kesimpulan utamanya)\n\
## Tema yang dibahas\n(setiap tema sebagai ### subjudul; di bawahnya pernyataan kunci dan alasan narasumber)\n\
## Pernyataan kunci\n(paling banyak 7 butir, ditulis sebagai parafrasa tanpa tanda kutip dan tanpa awalan label; sebut nama pembicara hanya bila namanya disebut di percakapan)\n\
## Belum terjawab\n(hanya pertanyaan yang diajukan di rekaman tetapi belum dijawab; jangan menambah pertanyaan riset sendiri)\n",
            Self::Umum => "## Gambaran umum\n(satu atau dua paragraf)\n\
## Isi pembahasan\n(setiap bagian sebagai ### subjudul dengan poin-poin singkat)\n\
## Poin penting\n(paling banyak 7)\n",
        };
        format!("Susun dokumen Markdown dengan bagian berikut, persis dengan judul ini dan urutan ini:\n{body}{end}")
    }
}

/// Aturan yang berlaku untuk semua tujuan.
pub(super) const COMMON_RULES: &str = "Tulis hanya yang benar-benar diucapkan; jangan menambah penilaian, label, atau kesimpulan sendiri. \
Transkrip berasal dari pengenalan suara otomatis: nama dan istilah bisa salah tulis, dan kalimat bisa muncul dua kali. Perbaiki ejaan nama dan istilah yang jelas keliru dari konteks. Kamu boleh melengkapi dengan pengetahuan umum yang kamu yakini benar dan sesuai konteks (arti sebuah istilah, siapa tokoh atau apa karya yang dimaksud, latar singkat) agar isinya lebih mudah dipahami, tetapi tulis tambahan itu secara wajar sebagai bagian dari penjelasan, tanpa label atau tanda khusus seperti \"Catatan:\", dan jangan menambahkannya bila kamu ragu. Pastikan tambahan itu tidak mengubah maksud pembicara. Jangan menebak siapa pembicaranya bila namanya tidak disebut, dan angka, tanggal, keputusan, tugas, serta pemilik tugas harus berasal dari transkrip. Abaikan kalimat yang janggal atau tampak seperti terjemahan kaku (jangan menjadikannya tugas atau keputusan). \
Patuhi batas jumlah butir di tiap kunci; lebih sedikit dan lebih tajam lebih baik daripada panjang dan berulang. \
Bila pembicara disebut namanya, pakai namanya dan jangan mengulang sebutan seperti \"Mereka (Profesor ...)\" di setiap kalimat.";

pub struct PromptInput<'a> {
    pub title: &'a str,
    pub purpose: Purpose,
    pub kind: MeetingKind,
    pub lines: &'a [Line],
    pub notes: Option<&'a str>,
    pub sections: Sections,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub system: String,
    pub user: String,
}

fn stamp(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

const PARA_CHARS: usize = 700;

pub fn transcript_text(lines: &[Line]) -> String {
    transcript_text_at(lines, false)
}

pub fn notes_have_markers(notes: Option<&str>) -> bool {
    let Some(n) = notes else { return false };
    n.split('[').skip(1).any(|rest| {
        let Some(end) = rest.find(']') else { return false };
        let t = &rest[..end];
        let parts: Vec<&str> = t.split(':').collect();
        (parts.len() == 2 || parts.len() == 3) && parts.iter().all(|p| !p.is_empty() && p.len() <= 2 + usize::from(t.len() > 5) && p.chars().all(|c| c.is_ascii_digit()))
    })
}

pub fn transcript_text_at(lines: &[Line], stamps: bool) -> String {
    let mut out = String::new();
    let mut para = String::new();
    let mut cur: Option<Option<&str>> = None;
    let flush = |out: &mut String, para: &mut String| {
        if !para.is_empty() {
            out.push_str(para.trim());
            out.push_str("\n\n");
            para.clear();
        }
    };
    for l in lines {
        let text = l.text.trim();
        if text.is_empty() {
            continue;
        }
        let sp = l.speaker.as_deref();
        if cur != Some(sp) {
            flush(&mut out, &mut para);
            if let Some(name) = sp {
                para.push_str(name);
                para.push_str(": ");
            }
            cur = Some(sp);
        } else if para.len() >= PARA_CHARS && para.trim_end().ends_with(['.', '?', '!', '…']) {
            flush(&mut out, &mut para);
        } else {
            para.push(' ');
        }
        if stamps && (para.is_empty() || para.ends_with(": ")) {
            para.insert_str(0, &format!("[{}] ", stamp(l.start_ms)));
        }
        para.push_str(text);
    }
    flush(&mut out, &mut para);
    out.trim_end().to_string()
}

fn marker_ms(line: &str) -> Option<u64> {
    let rest = line.trim_start().strip_prefix('[')?;
    let t = &rest[..rest.find(']')?];
    let nums: Option<Vec<u64>> = t.split(':').map(|p| if !p.is_empty() && p.len() <= 2 && p.chars().all(|c| c.is_ascii_digit()) { p.parse().ok() } else { None }).collect();
    match nums?.as_slice() {
        [m, s] => Some((m * 60 + s) * 1000),
        [h, m, s] => Some((h * 3600 + m * 60 + s) * 1000),
        _ => None,
    }
}

pub fn notes_for_part(notes: Option<&str>, from_ms: u64, to_ms: Option<u64>) -> Option<String> {
    let n = notes.map(str::trim).filter(|n| !n.is_empty())?;
    if !notes_have_markers(Some(n)) {
        return if to_ms.is_none() { Some(n.to_string()) } else { None };
    }
    let (mut general, mut mine, mut keep): (Vec<&str>, Vec<&str>, Option<bool>) = (Vec::new(), Vec::new(), None);
    for line in n.lines() {
        if let Some(ms) = marker_ms(line) {
            keep = Some(ms >= from_ms && to_ms.is_none_or(|e| ms < e));
        }
        match keep {
            Some(true) => mine.push(line),
            Some(false) => {}
            None => general.push(line),
        }
    }
    if to_ms.is_none() {
        mine.splice(0..0, general);
    }
    let out = mine.join("\n");
    (!out.trim().is_empty()).then_some(out)
}

fn notes_intro(marked: bool, doc: bool) -> String {
    const HOW: &str = "Tulis tiap catatan sebagai satu kalimat singkat berawalan \"Catatan Anda:\" dengan kata-kata yang sama seperti di catatan, \
tanpa tafsiran, tanpa komentar tentang catatannya (misalnya \"menandakan adanya...\"), tanpa tanda kutip, dan jangan menyebutnya berasal dari transkrip. \
Jangan mengulangnya di bagian poin penting.";
    let place = if doc {
        "Letakkan tiap catatan di bagian yang dibahas pada waktu tersebut; catatan tanpa waktu taruh di bagian yang paling cocok."
    } else {
        "Taruh semua catatan di akhir paragraf ringkasan, setelah isi utama selesai; jangan menyelipkannya di tengah kalimat atau di antara isi."
    };
    if marked {
        format!("\nCatatan pribadi pemilik aplikasi selama merekam. Tulisan yang diawali [mm:ss] ditulis pada momen yang ia tandai, sesuai waktu di awal paragraf transkrip. \
{place} Jangan menulis cap waktunya. {HOW}\n")
    } else {
        format!("\nCatatan pribadi pemilik aplikasi selama merekam. {place} {HOW}\n")
    }
}

pub fn build_prompt(input: &PromptInput) -> Prompt {
    let langs: BTreeSet<&str> = input.lines.iter().filter_map(|l| l.lang.as_deref()).collect();
    let mixed = langs.iter().any(|l| *l != "id");
    let lang_note = if langs.is_empty() {
        String::new()
    } else {
        let names: Vec<&str> = langs.iter().map(|l| display_name(l)).collect();
        format!("Bahasa yang terdeteksi di transkrip: {}. ", names.join(", "))
    };

    let mut fields: Vec<&str> = Vec::new();
    let s = input.sections;
    let pu = input.purpose;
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

    let system = format!(
        "{role} {lang_note}\
Tulis SEMUA isi jawaban dalam bahasa Indonesia yang baku dan ringkas, apa pun bahasa rekamannya{mixed}. \
Pertahankan nama orang, nama produk, angka, tanggal, dan istilah teknis seperti aslinya. \
{speakers} {common} \
Bila sebuah bagian kosong, beri daftar kosong. \
Jawab hanya dengan satu objek JSON tanpa teks lain, dengan kunci:\n{fields}",
        role = pu.role(),
        speakers = speaker_rule(input.kind, pu),
        common = COMMON_RULES,
        mixed = if mixed { " (terjemahkan bagian yang bukan bahasa Indonesia)" } else { "" },
        fields = fields.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n"),
    );

    let mut user = format!("Judul {}: {}\n\nTranskrip:\n\n", pu.unit(), input.title);
    let marked = notes_have_markers(input.notes);
    user.push_str(&transcript_text_at(input.lines, marked));
    user.push('\n');
    if let Some(n) = input.notes.map(str::trim).filter(|n| !n.is_empty()) {
        user.push_str(&notes_intro(marked, false));
        user.push_str(n);
        user.push('\n');
    }
    Prompt { system, user }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Action {
    pub tugas: String,
    #[serde(default)]
    pub pemilik: Option<String>,
    #[serde(default)]
    pub tenggat: Option<String>,
}

fn speaker_rule(kind: MeetingKind, purpose: Purpose) -> &'static str {
    match (kind, purpose) {
        (MeetingKind::Online, Purpose::Belajar | Purpose::Seminar) => "Transkrip ditulis sebagai paragraf. Label \"Mereka:\" menandai suara dari video atau acara (pembicara), dan \"Saya:\" menandai pemilik aplikasi yang sesekali bersuara; paragraf tanpa label masih milik pembicara sebelumnya. Anggap \"Mereka\" sebagai pembicara materi dan jangan menulis kata \"Mereka\" di hasil.",
        (MeetingKind::Online, Purpose::Wawancara | Purpose::Umum) => "Transkrip ditulis sebagai paragraf. Label \"Mereka:\" hanya menandai suara yang masuk lewat komputer; itu bukan nama orang dan bisa berisi beberapa pembicara sekaligus yang tidak dibedakan. Jangan menulis kata \"Mereka\" sebagai nama atau pelaku; sebut \"pembicara\" atau \"narasumber\", atau nama bila disebut di percakapan. \"Saya\" adalah pemilik aplikasi. Jangan menulis parafrasa sebagai kutipan.",
        (MeetingKind::Online, _) => "Transkrip ditulis sebagai paragraf; label \"Saya:\" atau \"Mereka:\" muncul setiap kali pembicara berganti, dan paragraf tanpa label masih milik pembicara sebelumnya. \"Saya\" adalah pemilik aplikasi; \"Mereka\" adalah pihak lain. Bila tugas diambil oleh \"Saya\", tulis pemiliknya \"Saya\".",
        (MeetingKind::InPerson, _) => "Rekaman tatap muka ini berasal dari satu mikrofon di ruangan dan ditulis sebagai paragraf tanpa label pembicara. Sebut nama orang atau pemilik tugas hanya bila namanya disebut di percakapan; selain itu null.",
    }
}

fn lang_rule(lines: &[Line]) -> String {
    let langs: BTreeSet<&str> = lines.iter().filter_map(|l| l.lang.as_deref()).collect();
    let mixed = langs.iter().any(|l| *l != "id");
    format!(
        "Tulis SEMUA isi dalam bahasa Indonesia yang baku dan enak dibaca, apa pun bahasa rapatnya{}. Pertahankan nama orang, nama produk, angka, tanggal, dan istilah teknis seperti aslinya.",
        if mixed { " (terjemahkan bagian yang bukan bahasa Indonesia)" } else { "" }
    )
}

pub fn build_document_prompt(input: &PromptInput, part: Option<(usize, usize)>) -> Prompt {
    let pu = input.purpose;
    let base = format!("{} {} {}", lang_rule(input.lines), speaker_rule(input.kind, pu), COMMON_RULES);
    let system = match part {
        None => format!("{} Tulis rangkuman lengkap {} untuk orang yang tidak mengikutinya. {base}\n\n{}", pu.role(), pu.unit(), pu.layout()),
        Some((i, n)) => format!(
            "Kamu mencatat bagian {i} dari {n} sebuah {unit} secara rinci. Catatan ini nanti digabung dengan bagian lain menjadi satu dokumen. {base} \
Tulis Markdown: setiap topik di bagian ini sebagai ### subjudul, dengan poin-poin singkat berisi isi pembahasan, pendapat tiap pihak, angka atau data, istilah penting beserta artinya, contoh, tanya jawab, dan keputusan atau tugas yang disebut. \
Jangan menulis gambaran umum seluruh {unit}, jangan menulis cap waktu, dan jawab hanya dengan Markdown.",
            unit = pu.unit()
        ),
    };
    let marked = notes_have_markers(input.notes);
    let mut user = format!("Judul {}: {}\n\nTranskrip:\n\n{}\n", pu.unit(), input.title, transcript_text_at(input.lines, marked));
    if let Some(n) = input.notes.map(str::trim).filter(|n| !n.is_empty()) {
        user.push_str(&notes_intro(marked, true));
        user.push_str(n);
        user.push('\n');
    }
    Prompt { system, user }
}

pub fn build_document_merge(title: &str, kind: MeetingKind, purpose: Purpose, lines: &[Line], notes: &[String]) -> Prompt {
    let system = format!(
        "Kamu menyusun rangkuman lengkap sebuah {} dari catatan rinci per bagian, untuk orang yang tidak mengikutinya. {} {} {} {} \
Gabungkan topik yang sama dari beberapa bagian, buang pengulangan, tetapi jangan membuang detail penting, angka, atau sanggahan.\n\n{}",
        purpose.unit(),
        purpose.role(),
        lang_rule(lines),
        speaker_rule(kind, purpose),
        COMMON_RULES,
        purpose.layout()
    );
    let mut user = format!("Judul {}: {title}\n\nCatatan per bagian (berurutan):\n", purpose.unit());
    for (i, n) in notes.iter().enumerate() {
        user.push_str(&format!("\n--- Bagian {} ---\n{}\n", i + 1, n.trim()));
    }
    Prompt { system, user }
}

pub fn normalize_text(s: &str) -> String {
    s.chars()
        .filter_map(|c| match c {
            '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => Some(' '),
            '\u{2010}' | '\u{2011}' => Some('-'),
            '\u{00AD}' | '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}' => None,
            c => Some(c),
        })
        .collect()
}

pub fn clean_document(text: &str) -> Option<String> {
    let text = &normalize_text(text);
    let mut t = text.trim();
    if t.starts_with("```") {
        t = t.trim_start_matches("```markdown").trim_start_matches("```md").trim_start_matches("```");
        t = t.trim_end().trim_end_matches("```");
    }
    let lines: Vec<&str> = t.lines().skip_while(|l| l.starts_with("# ") || l.trim().is_empty()).collect();
    let out = lines.join("\n").trim().to_string();
    (out.len() >= 80 && out.contains("##")).then_some(out)
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Summary {
    #[serde(default)]
    pub ringkasan: String,
    #[serde(default)]
    pub keputusan: Vec<String>,
    #[serde(default)]
    pub tindak_lanjut: Vec<Action>,
    #[serde(default)]
    pub pertanyaan_terbuka: Vec<String>,
}

impl Summary {
    pub fn limit(mut self, purpose: Purpose) -> Self {
        fn tidy(v: &mut Vec<String>, max: usize) {
            let mut seen = BTreeSet::new();
            v.retain(|x| !x.trim().is_empty() && seen.insert(x.trim().to_lowercase()));
            v.truncate(max);
        }
        let (decisions, actions, questions) = match purpose {
            Purpose::Rapat => (10, 12, 5),
            Purpose::Belajar => (8, 0, 6),
            Purpose::Seminar => (8, 5, 5),
            Purpose::Wawancara => (7, 0, 5),
            Purpose::Umum => (7, 0, 5),
        };
        tidy(&mut self.keputusan, decisions);
        tidy(&mut self.pertanyaan_terbuka, questions);
        let mut seen = BTreeSet::new();
        self.tindak_lanjut.retain(|a| !a.tugas.trim().is_empty() && seen.insert(a.tugas.trim().to_lowercase()));
        self.tindak_lanjut.truncate(actions);
        self
    }
}

pub fn parse_summary(text: &str) -> Result<Summary> {
    let start = text.find('{').ok_or_else(|| anyhow!("jawaban model tidak berisi JSON"))?;
    let end = text.rfind('}').ok_or_else(|| anyhow!("JSON dari model tidak lengkap"))?;
    if end < start {
        return Err(anyhow!("JSON dari model tidak lengkap"));
    }
    let mut sm: Summary = serde_json::from_str(&text[start..=end]).context("JSON dari model tidak sesuai format ringkasan")?;
    sm.ringkasan = normalize_text(&sm.ringkasan);
    sm.keputusan.iter_mut().for_each(|x| *x = normalize_text(x));
    sm.pertanyaan_terbuka.iter_mut().for_each(|x| *x = normalize_text(x));
    sm.tindak_lanjut.iter_mut().for_each(|a| a.tugas = normalize_text(&a.tugas));
    Ok(sm)
}

fn cut(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut n = max;
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    &text[..n]
}

fn summary_text(sm: &Summary) -> String {
    let mut out = String::new();
    if !sm.ringkasan.is_empty() {
        out.push_str(&format!("Ringkasan: {}\n", sm.ringkasan));
    }
    if !sm.keputusan.is_empty() {
        out.push_str(&format!("Keputusan: {}\n", sm.keputusan.join("; ")));
    }
    if !sm.tindak_lanjut.is_empty() {
        let items: Vec<&str> = sm.tindak_lanjut.iter().map(|a| a.tugas.as_str()).collect();
        out.push_str(&format!("Tindak lanjut: {}\n", items.join("; ")));
    }
    if !sm.pertanyaan_terbuka.is_empty() {
        out.push_str(&format!("Belum terjawab: {}\n", sm.pertanyaan_terbuka.join("; ")));
    }
    out
}

pub fn build_question(input: &PromptInput, summary: Option<&Summary>, document: Option<&str>, question: &str, max_chars: usize) -> Prompt {
    let unit = input.purpose.unit();
    let system = format!(
        "Kamu asisten yang membantu memahami satu {unit}. Sumbermu: ringkasan, rangkuman lengkap, dan transkrip {unit} itu. \
Jawab dalam bahasa Indonesia, jelas dan langsung, apa pun bahasa rekamannya.\n\
- Pertanyaan tentang isi: jawab dari sumber, singkat (paling banyak 4 kalimat), dan sebutkan waktu bagian transkrip yang mendukung dalam format [mm:ss]. Jangan mengarang fakta, angka, atau nama.\n\
- Pertanyaan yang meminta analisis, penilaian, saran, atau pendapat (misalnya bagian paling menarik, paling penting, paling kuat, kelemahan, atau apa yang sebaiknya dibahas lebih lanjut): berikan analisis dan pendapat yang logis dan beralasan berdasarkan isi sumber. Tandai bagian yang merupakan penilaianmu, misalnya dengan \"Menurut saya\", lalu jelaskan alasannya dengan merujuk isi. Boleh sampai satu paragraf pendek atau daftar singkat.\n\
- Jangan menjawab hanya bahwa {unit} tidak membahasnya bila pertanyaan meminta penilaian: nilailah dari yang ada. Katakan tidak dibahas hanya untuk fakta yang memang tidak ada di sumber."
    );
    let fmt = |l: &Line| match &l.speaker {
        Some(sp) => format!("[{}] {}: {}\n", stamp(l.start_ms), sp, l.text.trim()),
        None => format!("[{}] {}\n", stamp(l.start_ms), l.text.trim()),
    };
    let mut head = format!("Judul {unit}: {}\n", input.title);
    if let Some(sm) = summary {
        head.push_str(&summary_text(sm));
    }
    let tail = format!("\nPertanyaan: {}\n", question.trim());
    let mut budget = max_chars.saturating_sub(head.len() + tail.len() + 80);
    let all: String = input.lines.iter().map(fmt).collect();
    let doc = document.map(str::trim).filter(|d| !d.is_empty()).map(|d| {
        let share = if all.len() <= budget / 2 { budget / 2 } else { budget * 4 / 10 };
        cut(d, share.max(1_000).min(budget / 2))
    });
    let doc_block = doc.map(|d| format!("\nRangkuman lengkap:\n{d}\n")).unwrap_or_default();
    budget = budget.saturating_sub(doc_block.len());
    let body = if all.len() <= budget {
        all
    } else {
        let ask = ["pertanyaan", "tanya", "bertanya", "penanya"].iter().any(|k| question.to_lowercase().contains(k));
        let words: Vec<String> = question.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 4).map(str::to_string).collect();
        let n = input.lines.len();
        let mut scored: Vec<(usize, usize)> = input
            .lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let t = l.text.to_lowercase();
                let hits = words.iter().filter(|w| t.contains(w.as_str())).count();
                (hits + usize::from(ask && t.contains('?')), i)
            })
            .filter(|(sc, _)| *sc > 0)
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut keep = vec![false; n];
        let mut size = 0;
        let add = |j: usize, keep: &mut Vec<bool>, size: &mut usize, limit: usize| {
            if keep[j] {
                return;
            }
            let len = fmt(&input.lines[j]).len();
            if *size + len <= limit {
                keep[j] = true;
                *size += len;
            }
        };
        for (_, i) in scored {
            for j in i.saturating_sub(1)..(i + 2).min(n) {
                add(j, &mut keep, &mut size, budget * 6 / 10);
            }
        }
        let step = (n / (budget.saturating_sub(size) / 60).max(1)).max(1);
        let mut i = 0;
        while i < n && size < budget {
            add(i, &mut keep, &mut size, budget);
            i += step;
        }
        input.lines.iter().zip(keep).filter(|(_, k)| *k).map(|(l, _)| fmt(l)).collect::<Vec<_>>().join("")
    };
    Prompt { system, user: format!("{head}{doc_block}\nTranskrip:\n{body}{tail}") }
}

pub fn cited_times(answer: &str) -> Vec<u64> {
    let mut out = Vec::new();
    for part in answer.split('[').skip(1) {
        let Some(inner) = part.split(']').next() else { continue };
        let nums: Vec<u64> = inner.split(':').filter_map(|x| x.trim().parse().ok()).collect();
        let secs = match nums.as_slice() {
            [m, s] if inner.split(':').count() == 2 => m * 60 + s,
            [h, m, s] if inner.split(':').count() == 3 => h * 3600 + m * 60 + s,
            _ => continue,
        };
        if !out.contains(&secs) {
            out.push(secs);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines() -> Vec<Line> {
        vec![
            Line { start_ms: 8_000, speaker: Some("Saya".into()), text: "Kita mulai.".into(), lang: Some("id".into()) },
            Line { start_ms: 65_000, speaker: Some("Mereka".into()), text: "The build passed 41 of 44 tests.".into(), lang: Some("en".into()) },
        ]
    }

    #[test]
    fn always_asks_for_indonesian_and_names_detected_languages() {
        let l = lines();
        let p = build_prompt(&PromptInput { title: "Evaluasi rilis", purpose: Purpose::Rapat, kind: MeetingKind::Online, lines: &l, notes: None, sections: Sections::default() });
        assert!(p.system.contains("dalam bahasa Indonesia"));
        assert!(p.system.contains("terdeteksi di transkrip: Inggris, Indonesia"));
        assert!(p.system.contains("terjemahkan"));
        assert!(p.user.contains("Saya: Kita mulai.\n\nMereka: The build passed"));
        assert!(!p.user.contains("[01:05]"));
    }

    #[test]
    fn in_person_lines_have_no_speaker() {
        let l = vec![Line { start_ms: 3_725_000, speaker: None, text: "Oke.".into(), lang: Some("id".into()) }];
        let p = build_prompt(&PromptInput { title: "t", purpose: Purpose::Rapat, kind: MeetingKind::InPerson, lines: &l, notes: Some("ingat anggaran"), sections: Sections::default() });
        assert!(p.user.contains("Transkrip:\n\nOke.\n"));
        assert!(!p.user.contains("[1:02:05]"));
        assert!(p.system.contains("tatap muka"));
        assert!(!p.system.contains("terjemahkan"));
        assert!(p.user.contains("ingat anggaran"));
    }

    #[test]
    fn disabled_sections_are_not_requested() {
        let l = lines();
        let sections = Sections { open_questions: false, ..Default::default() };
        let p = build_prompt(&PromptInput { title: "t", purpose: Purpose::Rapat, kind: MeetingKind::Online, lines: &l, notes: None, sections });
        assert!(!p.system.contains("pertanyaan_terbuka"));
        assert!(p.system.contains("tindak_lanjut"));
    }

    #[test]
    fn parses_fenced_json() {
        let s = parse_summary("Berikut hasilnya:\n```json\n{\"ringkasan\":\"Rilis digeser.\",\"tindak_lanjut\":[{\"tugas\":\"Kirim catatan\",\"pemilik\":\"Saya\",\"tenggat\":null}]}\n```").unwrap();
        assert_eq!(s.ringkasan, "Rilis digeser.");
        assert_eq!(s.tindak_lanjut[0].pemilik.as_deref(), Some("Saya"));
        assert!(s.keputusan.is_empty());
    }

    #[test]
    fn question_prompt_picks_relevant_lines_when_long() {
        let mut l: Vec<Line> = (0..300).map(|i| Line { start_ms: i * 4_000, speaker: None, text: format!("Pembahasan umum nomor {i} tentang banyak hal."), lang: None }).collect();
        l[200].text = "Rilis digeser ke Kamis karena perbaikan loopback.".into();
        let input = PromptInput { title: "R", purpose: Purpose::Rapat, kind: MeetingKind::InPerson, lines: &l, notes: None, sections: Sections::default() };
        let p = build_question(&input, None, None, "Kapan rilis dijadwalkan?", 4_000);
        assert!(p.user.len() <= 4_000);
        assert!(p.user.contains("Rilis digeser ke Kamis"));
        assert!(p.system.contains("bahasa Indonesia"));
    }

    #[test]
    fn question_prompt_carries_summary_document_and_spread_lines() {
        let l: Vec<Line> = (0..400).map(|i| Line { start_ms: i * 4_000, speaker: None, text: format!("Kalimat nomor {i} tentang banyak hal berbeda."), lang: None }).collect();
        let input = PromptInput { title: "S", purpose: Purpose::Seminar, kind: MeetingKind::InPerson, lines: &l, notes: None, sections: Sections::default() };
        let sm = Summary { ringkasan: "Seminar geopolitik.".into(), keputusan: vec!["Lanjut tahun depan".into()], ..Default::default() };
        let doc = "## Topik\n".to_string() + &"Isi rangkuman. ".repeat(2_000);
        let p = build_question(&input, Some(&sm), Some(&doc), "Bagian mana yang paling menarik?", 8_000);
        assert!(p.user.len() <= 8_000);
        assert!(p.user.contains("Seminar geopolitik.") && p.user.contains("Lanjut tahun depan"));
        assert!(p.user.contains("Rangkuman lengkap:"));
        assert!(p.user.contains("Kalimat nomor 399") || p.user.contains("Kalimat nomor 390") || p.user.contains("nomor 38"), "baris akhir ikut terambil");
        assert!(p.system.contains("Menurut saya") && p.system.contains("analisis"));
    }

    #[test]
    fn question_about_questions_prefers_lines_with_question_marks() {
        let mut l: Vec<Line> = (0..400).map(|i| Line { start_ms: i * 4_000, speaker: None, text: format!("Penjelasan nomor {i} tentang ekonomi."), lang: None }).collect();
        l[350].text = "Bagaimana dampak tarif terhadap Eropa?".into();
        let input = PromptInput { title: "S", purpose: Purpose::Seminar, kind: MeetingKind::InPerson, lines: &l, notes: None, sections: Sections::default() };
        let p = build_question(&input, None, None, "Pertanyaan mana yang paling berbobot?", 3_000);
        assert!(p.user.contains("dampak tarif"));
    }

    #[test]
    fn transcript_is_paragraphs_with_labels_only_on_change() {
        let mk = |sp: Option<&str>, t: &str| Line { start_ms: 0, speaker: sp.map(str::to_string), text: t.into(), lang: None };
        let l = vec![
            mk(Some("Mereka"), "Jadi rilisnya kita geser."),
            mk(Some("Mereka"), "Ke hari Kamis."),
            mk(Some("Saya"), "Tunggu, loopback belum beres."),
            mk(Some("Mereka"), "Oke, kita cek besok."),
        ];
        assert_eq!(transcript_text(&l), "Mereka: Jadi rilisnya kita geser. Ke hari Kamis.\n\nSaya: Tunggu, loopback belum beres.\n\nMereka: Oke, kita cek besok.");
        let solo: Vec<Line> = (0..60).map(|i| mk(None, &format!("Kalimat nomor {i} tentang anggaran tahun depan."))).collect();
        let t = transcript_text(&solo);
        assert!(!t.contains('['), "tanpa cap waktu");
        assert!(t.matches("\n\n").count() >= 2, "dibagi beberapa paragraf");
        assert!(t.split("\n\n").all(|p| p.len() < 800));
    }

    #[test]
    fn document_prompt_has_layout_and_no_timestamps() {
        let l = lines();
        let p = build_document_prompt(&PromptInput { title: "Evaluasi", purpose: Purpose::Rapat, kind: MeetingKind::Online, lines: &l, notes: None, sections: Sections::default() }, None);
        assert!(p.system.contains("## Topik yang dibahas") && p.system.contains("bahasa Indonesia"));
        assert!(p.system.contains("terjemahkan"));
        assert!(!p.user.contains("[01:05]"));
        let part = build_document_prompt(&PromptInput { title: "Evaluasi", purpose: Purpose::Rapat, kind: MeetingKind::Online, lines: &l, notes: None, sections: Sections::default() }, Some((2, 5)));
        assert!(part.system.contains("bagian 2 dari 5"));
        assert_eq!(clean_document("```markdown\n# Judul\n\n## Gambaran umum\nRapat membahas rilis versi baru dan jadwal pengujian tim QA minggu depan.\n```").unwrap().lines().next(), Some("## Gambaran umum"));
        assert!(clean_document("maaf").is_none());
    }

    #[test]
    fn cited_times_are_parsed() {
        assert_eq!(cited_times("Rilis Kamis [13:20], lihat juga [1:02:05] dan [x]."), vec![800, 3725]);
    }

    #[test]
    fn rejects_non_json() {
        assert!(parse_summary("maaf, saya tidak bisa").is_err());
    }

    #[test]
    fn notes_markers_are_detected_and_stamped_into_the_transcript() {
        assert!(notes_have_markers(Some("[03:12] cek anggaran")));
        assert!(notes_have_markers(Some("awal\n[1:02:30] tanya vendor")));
        assert!(!notes_have_markers(Some("[lihat lampiran] dan [3] saja")));
        assert!(!notes_have_markers(None));
        let l = vec![
            Line { start_ms: 192_000, speaker: None, text: "Anggaran naik.".into(), lang: None },
            Line { start_ms: 3_750_000, speaker: Some("Saya".into()), text: "Setuju.".into(), lang: None },
        ];
        let t = transcript_text_at(&l, true);
        assert!(t.starts_with("[03:12] Anggaran naik."), "{t}");
        assert!(t.contains("[1:02:30] Saya: Setuju."), "{t}");
        assert_eq!(transcript_text_at(&l, false), transcript_text(&l));
        let input = PromptInput { title: "Rapat", purpose: Purpose::Rapat, kind: MeetingKind::InPerson, lines: &l, notes: Some("[03:12] cek anggaran"), sections: Sections::default() };
        let p = build_prompt(&input);
        assert!(p.user.contains("[03:12] Anggaran naik.") && p.user.contains("diawali [mm:ss]"));
        let plain = PromptInput { notes: Some("ingat kirim file"), ..input };
        assert!(!build_prompt(&plain).user.contains("[03:12]"));
    }

    #[test]
    fn notes_follow_the_part_their_marker_belongs_to() {
        let notes = "ingat umum\n[00:30] awal\nlanjutan\n[05:00] tengah\n[1:00:10] akhir";
        let a = notes_for_part(Some(notes), 0, Some(300_000)).unwrap();
        assert_eq!(a, "[00:30] awal\nlanjutan");
        let b = notes_for_part(Some(notes), 300_000, Some(3_600_000)).unwrap();
        assert_eq!(b, "[05:00] tengah");
        let c = notes_for_part(Some(notes), 3_600_000, None).unwrap();
        assert_eq!(c, "ingat umum\n[1:00:10] akhir");
        assert_eq!(notes_for_part(Some("tanpa penanda"), 0, Some(10)), None);
        assert_eq!(notes_for_part(Some("tanpa penanda"), 10, None).as_deref(), Some("tanpa penanda"));
        assert_eq!(notes_for_part(None, 0, None), None);
    }

    #[test]
    fn purposes_shape_the_prompt() {
        let l = vec![Line { start_ms: 0, speaker: Some("Mereka".into()), text: "Hari ini kita belajar tentang fotosintesis.".into(), lang: Some("id".into()) }];
        let mk = |purpose| build_prompt(&PromptInput { title: "t", purpose, kind: MeetingKind::Online, lines: &l, notes: None, sections: Sections::default() });
        let rapat = mk(Purpose::Rapat);
        assert!(rapat.system.contains("tindak_lanjut") && rapat.system.contains("notulen rapat"));
        let belajar = mk(Purpose::Belajar);
        assert!(!belajar.system.contains("tindak_lanjut"), "catatan belajar tidak punya tindak lanjut");
        assert!(belajar.system.contains("pertanyaan latihan") && belajar.user.starts_with("Judul materi:"));
        let seminar = mk(Purpose::Seminar);
        assert!(seminar.system.contains("tindak_lanjut") && seminar.system.contains("langkah berikutnya"));
        assert!(rapat.system.contains("jangan mengulang sebutan"), "aturan umum berlaku untuk semua tujuan");
    }

    #[test]
    fn document_layout_follows_purpose() {
        assert!(Purpose::Belajar.layout().contains("## Soal latihan"));
        assert!(Purpose::Seminar.layout().contains("## Tanya jawab"));
        assert!(Purpose::Rapat.layout().contains("## Keputusan"));
        assert!(!Purpose::Wawancara.layout().contains("## Tindak lanjut"));
        assert_eq!(Purpose::parse("belajar"), Purpose::Belajar);
        assert_eq!(Purpose::parse("apa saja"), Purpose::Rapat);
    }

    #[test]
    fn limit_trims_lists_per_purpose() {
        let raw = || Summary {
            ringkasan: "x".into(),
            keputusan: (0..12).map(|i| format!("poin {i}")).collect(),
            tindak_lanjut: (0..9).map(|i| Action { tugas: format!("langkah {i}"), pemilik: None, tenggat: None }).chain([Action { tugas: "Langkah 0".into(), pemilik: None, tenggat: None }]).collect(),
            pertanyaan_terbuka: (0..11).map(|i| format!("tanya {i}")).chain(["Tanya 1".to_string(), " ".to_string()]).collect(),
        };
        let s = raw().limit(Purpose::Seminar);
        assert_eq!((s.keputusan.len(), s.tindak_lanjut.len(), s.pertanyaan_terbuka.len()), (8, 5, 5));
        let b = raw().limit(Purpose::Belajar);
        assert_eq!((b.tindak_lanjut.len(), b.pertanyaan_terbuka.len()), (0, 6));
        let r = raw().limit(Purpose::Rapat);
        assert_eq!(r.tindak_lanjut.len(), 9, "duplikat Langkah 0 dibuang, sisanya utuh");
    }

    #[test]
    fn summary_fields_forbid_meeting_words_outside_meetings() {
        assert!(Purpose::Seminar.summary_field().contains("Seminar ini"));
        assert!(Purpose::Belajar.summary_field().contains("Materi ini"));
        assert!(!Purpose::Rapat.summary_field().contains("jangan menulis kata"));
    }

    #[test]
    fn normalize_text_replaces_glyphs_the_font_lacks() {
        assert_eq!(normalize_text("Da\u{202F}Vinci\u{00A0}Code contoh\u{2011}contoh"), "Da Vinci Code contoh-contoh");
        assert_eq!(normalize_text("ke\u{200B}kristenan\u{00AD}"), "kekristenan");
        let s = parse_summary("{\"ringkasan\":\"Opus\u{202F}Dei\",\"keputusan\":[\"Dan\u{00A0}Brown\"]}").unwrap();
        assert_eq!((s.ringkasan.as_str(), s.keputusan[0].as_str()), ("Opus Dei", "Dan Brown"));
        let d = clean_document(&format!("## Gambaran umum\n{}\n", "Da\u{202F}Vinci ".repeat(20))).unwrap();
        assert!(!d.contains('\u{202F}'));
    }

    #[test]
    fn online_interviews_do_not_treat_mereka_as_a_name() {
        let l = vec![Line { start_ms: 0, speaker: Some("Mereka".into()), text: "Halo.".into(), lang: Some("id".into()) }];
        let p = build_prompt(&PromptInput { title: "t", purpose: Purpose::Wawancara, kind: MeetingKind::Online, lines: &l, notes: None, sections: Sections::default() });
        assert!(p.system.contains("bukan nama orang") && p.system.contains("tanpa tanda kutip"));
    }

    #[test]
    fn common_rules_allow_background_but_not_guessed_speakers() {
        assert!(COMMON_RULES.contains("Jangan menebak siapa pembicaranya") && COMMON_RULES.contains("pengetahuan umum") && !COMMON_RULES.contains("Catatan: Brandon"));
        assert!(Purpose::Wawancara.decisions_field().contains("tidak semuanya dimulai"));
    }
}
