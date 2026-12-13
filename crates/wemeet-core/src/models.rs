
use std::path::{Path, PathBuf};

pub const BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: &'static str,
    pub file: &'static str,
    pub label: &'static str,
    /// Perkiraan ukuran berkas, MB.
    pub size_mb: u32,
    pub note: &'static str,
    pub recommended: bool,
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo { id: "small-q5", file: "ggml-small-q5_1.bin", label: "Small (ringkas)", size_mb: 190, note: "Paling ringan dan cepat; cocok untuk laptop lama", recommended: false },
    ModelInfo { id: "small", file: "ggml-small.bin", label: "Small", size_mb: 488, note: "Cepat, cukup untuk percakapan yang jelas", recommended: false },
    ModelInfo { id: "medium-q5", file: "ggml-medium-q5_0.bin", label: "Medium (ringkas)", size_mb: 539, note: "Seimbang untuk bahasa Indonesia, hemat RAM; bawaan tanpa GPU", recommended: true },
    ModelInfo { id: "medium", file: "ggml-medium.bin", label: "Medium", size_mb: 1533, note: "Seimbang untuk bahasa Indonesia", recommended: false },
    ModelInfo { id: "turbo-q5", file: "ggml-large-v3-turbo-q5_0.bin", label: "Large v3 Turbo (ringkas)", size_mb: 574, note: "Paling akurat, ukuran kecil; bawaan bila ada GPU", recommended: false },
    ModelInfo { id: "turbo", file: "ggml-large-v3-turbo.bin", label: "Large v3 Turbo", size_mb: 1624, note: "Paling akurat, paling berat", recommended: false },
];

impl ModelInfo {
    pub fn url(&self) -> String {
        format!("{BASE_URL}/{}", self.file)
    }
}

pub fn default_for(gpu: bool) -> &'static ModelInfo {
    by_id(if gpu { "turbo-q5" } else { "medium-q5" }).expect("model bawaan ada di daftar")
}

pub fn by_id(id: &str) -> Option<&'static ModelInfo> {
    MODELS.iter().find(|m| m.id.eq_ignore_ascii_case(id) || m.file.eq_ignore_ascii_case(id))
}

pub fn resolve(choice: &str, dir: &Path) -> (PathBuf, Option<&'static ModelInfo>) {
    match by_id(choice) {
        Some(m) => (dir.join(m.file), Some(m)),
        None => {
            let p = PathBuf::from(choice);
            let info = p.file_name().and_then(|f| f.to_str()).and_then(by_id);
            (p, info)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_short_names_and_paths() {
        let (p, m) = resolve("medium-q5", Path::new("models"));
        assert_eq!(p, Path::new("models").join("ggml-medium-q5_0.bin"));
        assert_eq!(m.unwrap().id, "medium-q5");
        let (p, m) = resolve("D:/x/ggml-small.bin", Path::new("models"));
        assert_eq!(p, PathBuf::from("D:/x/ggml-small.bin"));
        assert_eq!(m.unwrap().id, "small");
        assert!(resolve("lain.bin", Path::new("models")).1.is_none());
    }

    #[test]
    fn exactly_one_recommended_and_all_multilingual() {
        assert_eq!(MODELS.iter().filter(|m| m.recommended).count(), 1);
        assert!(MODELS.iter().all(|m| !m.file.contains(".en")));
    }
}
