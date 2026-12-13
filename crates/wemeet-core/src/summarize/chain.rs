
use serde::{Deserialize, Serialize};

/// Jenis penyedia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Groq,
    Claude,
    OpenAiCompat,
    /// Ollama di komputer ini.
    Ollama,
}

impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Provider::Groq => "Groq",
            Provider::Claude => "Claude",
            Provider::OpenAiCompat => "API lain",
            Provider::Ollama => "Ollama",
        }
    }
    pub fn sends_off_device(self) -> bool {
        !matches!(self, Provider::Ollama)
    }
    pub fn needs_key(self) -> bool {
        !matches!(self, Provider::Ollama)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub provider: Provider,
    pub model: String,
    #[serde(default)]
    pub base_url: Option<String>,
    pub key_last4: Option<String>,
    #[serde(default)]
    pub cooling_until: Option<u64>,
    #[serde(default)]
    pub invalid: bool,
    #[serde(default)]
    pub models: Vec<String>,
}

impl Entry {
    pub fn is_ready(&self, now: u64) -> bool {
        !self.invalid
            && (!self.provider.needs_key() || self.key_last4.is_some())
            && self.cooling_until.is_none_or(|t| t <= now)
    }
}

/// Mengapa satu percobaan gagal.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    RateLimited { retry_after: Option<u64> },
    /// 5xx.
    Server(u16),
    /// 401 atau 403.
    Unauthorized(u16),
    BadRequest(u16, String),
    NotSupported(u16, String),
    Timeout,
    Network(String),
    Invalid(String),
}

impl Failure {
    pub fn from_http(status: u16, retry_after: Option<&str>, body: &str) -> Self {
        match status {
            429 => Failure::RateLimited {
                retry_after: retry_after.and_then(|v| v.trim().parse::<f64>().ok()).map(|s| s.ceil() as u64),
            },
            401 | 403 => Failure::Unauthorized(status),
            500..=599 => Failure::Server(status),
            404 | 413 => Failure::NotSupported(status, body.chars().take(300).collect()),
            _ => Failure::BadRequest(status, body.chars().take(300).collect()),
        }
    }

    /// Label singkat untuk log pengiriman.
    pub fn short(&self) -> String {
        match self {
            Failure::RateLimited { .. } => "ditolak (429)".into(),
            Failure::Server(s) => format!("server bermasalah ({s})"),
            Failure::Unauthorized(s) => format!("key ditolak ({s})"),
            Failure::BadRequest(s, _) => format!("permintaan ditolak ({s})"),
            Failure::NotSupported(404, _) => "model tidak ditemukan (404)".into(),
            Failure::NotSupported(s, _) => format!("terlalu panjang untuk penyedia ini ({s})"),
            Failure::Timeout => "waktu habis".into(),
            Failure::Network(_) => "jaringan putus".into(),
            Failure::Invalid(_) => "jawaban tidak terbaca".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AttemptResult {
    Ok,
    Failed(Failure),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attempt {
    pub entry_id: String,
    pub name: String,
    pub provider: Provider,
    pub model: String,
    pub result: AttemptResult,
}

impl Attempt {
    pub fn sent_off_device(&self) -> bool {
        self.provider.sends_off_device()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunResult {
    /// Teks dari penyedia yang berhasil.
    pub output: Option<String>,
    /// Penyedia yang berhasil.
    pub used: Option<String>,
    /// Semua percobaan, berurutan.
    pub attempts: Vec<Attempt>,
    pub stopped_by: Option<Failure>,
}

/// Urutan penyedia.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chain {
    pub entries: Vec<Entry>,
    /// Pindah otomatis ke berikutnya bila gagal.
    pub failover: bool,
    /// Lama istirahat bila 429 tanpa `Retry-After`.
    #[serde(default = "default_cooldown")]
    pub default_cooldown_secs: u64,
}

fn default_cooldown() -> u64 {
    60
}

impl Chain {
    pub fn new(entries: Vec<Entry>) -> Self {
        Self { entries, failover: true, default_cooldown_secs: default_cooldown() }
    }

    /// Penyedia yang akan dicoba pertama saat ini.
    pub fn primary(&self, now: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.is_ready(now))
    }

    pub fn run<F>(&mut self, now: u64, mut call: F) -> RunResult
    where
        F: FnMut(&Entry) -> Result<String, Failure>,
    {
        let mut res = RunResult { output: None, used: None, attempts: Vec::new(), stopped_by: None };
        for e in &mut self.entries {
            if e.cooling_until.is_some_and(|t| t <= now) {
                e.cooling_until = None;
            }
        }
        let order: Vec<usize> = (0..self.entries.len()).filter(|&i| self.entries[i].is_ready(now)).collect();

        for (n, i) in order.into_iter().enumerate() {
            if n > 0 && !self.failover {
                break;
            }
            let e = &mut self.entries[i];
            let outcome = call(e);
            let attempt = |r| Attempt {
                entry_id: e.id.clone(),
                name: e.name.clone(),
                provider: e.provider,
                model: e.model.clone(),
                result: r,
            };
            match outcome {
                Ok(text) => {
                    res.attempts.push(attempt(AttemptResult::Ok));
                    res.used = Some(e.id.clone());
                    res.output = Some(text);
                    return res;
                }
                Err(f) => {
                    res.attempts.push(attempt(AttemptResult::Failed(f.clone())));
                    match &f {
                        Failure::RateLimited { retry_after } => {
                            e.cooling_until = Some(now + retry_after.unwrap_or(self.default_cooldown_secs));
                        }
                        Failure::Server(_) => e.cooling_until = Some(now + 30),
                        Failure::Unauthorized(_) => e.invalid = true,
                        Failure::BadRequest(..) => {
                            res.stopped_by = Some(f);
                            return res;
                        }
                        Failure::Timeout | Failure::Network(_) | Failure::Invalid(_) | Failure::NotSupported(..) => {}
                    }
                }
            }
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, p: Provider) -> Entry {
        Entry {
            id: id.into(),
            name: id.into(),
            provider: p,
            model: "m".into(),
            base_url: None,
            models: Vec::new(),
            key_last4: if p.needs_key() { Some("abcd".into()) } else { None },
            cooling_until: None,
            invalid: false,
        }
    }

    fn chain() -> Chain {
        Chain::new(vec![entry("groq", Provider::Groq), entry("claude", Provider::Claude), entry("lokal", Provider::Ollama)])
    }

    #[test]
    fn first_ready_provider_is_used() {
        let mut c = chain();
        let r = c.run(1000, |e| Ok(format!("dari {}", e.id)));
        assert_eq!(r.used.as_deref(), Some("groq"));
        assert_eq!(r.attempts.len(), 1);
    }

    #[test]
    fn rate_limit_moves_to_backup_and_cools_down() {
        let mut c = chain();
        let r = c.run(1000, |e| {
            if e.id == "groq" {
                Err(Failure::from_http(429, Some("12"), ""))
            } else {
                Ok("ok".into())
            }
        });
        assert_eq!(r.used.as_deref(), Some("claude"));
        assert_eq!(r.attempts.len(), 2);
        assert_eq!(c.entries[0].cooling_until, Some(1012));
        // Selama istirahat, groq dilewati.
        assert_eq!(c.primary(1005).unwrap().id, "claude");
        let r = c.run(1013, |_| Ok("ok".into()));
        assert_eq!(r.used.as_deref(), Some("groq"));
    }

    #[test]
    fn unauthorized_marks_key_invalid() {
        let mut c = chain();
        let r = c.run(0, |e| if e.id == "groq" { Err(Failure::from_http(401, None, "")) } else { Ok("ok".into()) });
        assert_eq!(r.used.as_deref(), Some("claude"));
        assert!(c.entries[0].invalid);
        assert_eq!(c.primary(10_000).unwrap().id, "claude");
    }

    #[test]
    fn bad_request_stops_the_chain() {
        let mut c = chain();
        let r = c.run(0, |_| Err(Failure::from_http(400, None, "format salah")));
        assert!(r.output.is_none());
        assert_eq!(r.attempts.len(), 1);
        assert!(matches!(r.stopped_by, Some(Failure::BadRequest(400, _))));
    }

    #[test]
    fn too_large_or_missing_model_moves_on() {
        let mut c = chain();
        let r = c.run(0, |e| match e.id.as_str() {
            "groq" => Err(Failure::from_http(413, None, "TPM")),
            "claude" => Err(Failure::from_http(404, None, "model")),
            _ => Ok("lokal".into()),
        });
        assert_eq!(r.used.as_deref(), Some("lokal"));
        assert!(c.entries.iter().all(|e| e.cooling_until.is_none() && !e.invalid));
    }

    #[test]
    fn network_errors_fall_through_to_local() {
        let mut c = chain();
        let r = c.run(0, |e| if e.provider == Provider::Ollama { Ok("lokal".into()) } else { Err(Failure::Timeout) });
        assert_eq!(r.used.as_deref(), Some("lokal"));
        let sent: Vec<_> = r.attempts.iter().filter(|a| a.sent_off_device()).map(|a| a.entry_id.as_str()).collect();
        assert_eq!(sent, ["groq", "claude"]);
    }

    #[test]
    fn failover_off_tries_only_the_primary() {
        let mut c = chain();
        c.failover = false;
        let r = c.run(0, |_| Err(Failure::Server(503)));
        assert!(r.output.is_none());
        assert_eq!(r.attempts.len(), 1);
    }

    #[test]
    fn entries_without_key_are_skipped() {
        let mut c = chain();
        c.entries[0].key_last4 = None;
        assert_eq!(c.primary(0).unwrap().id, "claude");
    }

    #[test]
    fn retry_after_with_fraction_rounds_up() {
        assert_eq!(Failure::from_http(429, Some("2.4"), ""), Failure::RateLimited { retry_after: Some(3) });
    }
}
