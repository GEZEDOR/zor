use crate::audio::AudioChunk;
use crate::config::{LanguageMode, PunctuationMode};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tinyasr::lid::Mode as LidMode;
use tinyasr::{Event, Files, Models, Options, Session, Word};

pub struct AsrEngine {
    pub models: Models,
    pub lid: Option<tinyasr::lid::Model>,
}

#[derive(Clone, Debug)]
pub struct LiveUpdate {
    pub committed: String,
    pub partial: String,
    pub lang_badge: String,
    pub rms: f32,
    pub voice_send_triggered: bool,
}

#[derive(Clone, Debug)]
pub struct SessionResult {
    pub text: String,
    pub lang: String,
}

fn find_models_dir() -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("models"));
            if let Some(p1) = dir.parent() {
                candidates.push(p1.join("models"));
                if let Some(p2) = p1.parent() {
                    candidates.push(p2.join("models"));
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("models"));
    }

    for dir in candidates {
        if dir.join("en-ru-uk.tzf").exists() && dir.join("silero_vad.onnx").exists() {
            return Ok(dir);
        }
    }

    Err("Не найдена папка models/ с файлами en-ru-uk.tzf и silero_vad.onnx".to_string())
}

impl AsrEngine {
    pub fn load() -> Result<Arc<Self>, String> {
        let dir = find_models_dir()?;
        Self::load_from(&dir)
    }

    pub fn load_from(dir: &Path) -> Result<Arc<Self>, String> {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 4))
            .unwrap_or(4);

        let asr_path = dir.join("en-ru-uk.tzf");
        let vad_path = dir.join("silero_vad.onnx");
        let lid_path = dir.join("tinylid.bin");

        let asr_bytes =
            std::fs::read(&asr_path).map_err(|e| format!("Ошибка чтения en-ru-uk.tzf: {e}"))?;
        let vad_bytes =
            std::fs::read(&vad_path).map_err(|e| format!("Ошибка чтения silero_vad.onnx: {e}"))?;

        let mut models = Models::load(Files {
            asr: &asr_bytes,
            vad: &vad_bytes,
        })
        .map_err(|e| format!("Ошибка загрузки TinyASR: {e}"))?;
        models.set_threads(threads);

        let lid = if lid_path.exists() {
            if let Ok(lid_bytes) = std::fs::read(&lid_path) {
                if let Ok(mut m) = tinyasr::lid::Model::from_bytes(&lid_bytes) {
                    let _ = m.set_vad(&vad_bytes);
                    m.set_threads(threads);
                    Some(m)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        Ok(Arc::new(Self { models, lid }))
    }

    pub fn detect_ru_or_en(&self, audio: &[f32]) -> &'static str {
        let Some(lid) = self.lid.as_ref() else {
            return "ru";
        };
        let speech = lid.speech(audio);
        let clip = speech.as_deref().filter(|s| s.len() >= 2400).unwrap_or(audio);
        if clip.len() < 1600 {
            return "ru";
        }
        let probs = lid.predict_parallel(clip, LidMode::Fast);
        let restricted = lid.restrict(&probs, &["ru", "en"]);
        let top = lid.top(&restricted, 2);

        let mut p_ru = 0.0f32;
        let mut p_en = 0.0f32;
        for (lang, p) in top {
            if lang.eq_ignore_ascii_case("ru") {
                p_ru = p;
            } else if lang.eq_ignore_ascii_case("en") {
                p_en = p;
            }
        }

        if p_en > p_ru * 1.15 && p_en >= 0.42 {
            "en"
        } else {
            "ru"
        }
    }
}

fn strip_punct_chars(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '—' | '–' | '…' | '«' | '»' | '"'))
        .collect()
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

pub fn postprocess_text(raw: &str, punct: PunctuationMode, auto_cap: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    match punct {
        PunctuationMode::Auto => {
            if auto_cap {
                trimmed.to_string()
            } else {
                trimmed.to_lowercase()
            }
        }
        PunctuationMode::Off => {
            let cleaned: Vec<String> = trimmed
                .split_whitespace()
                .map(strip_punct_chars)
                .filter(|w| !w.is_empty())
                .collect();
            let joined = cleaned.join(" ");
            if auto_cap {
                capitalize_first(&joined.to_lowercase())
            } else {
                joined.to_lowercase()
            }
        }
        PunctuationMode::VoiceCommands => {
            let tokens: Vec<String> = trimmed
                .split_whitespace()
                .map(strip_punct_chars)
                .filter(|w| !w.is_empty())
                .collect();

            let mut out = String::new();
            let mut cap_next = auto_cap;
            let mut i = 0usize;

            while i < tokens.len() {
                let w0 = tokens[i].to_lowercase();
                let w1 = tokens.get(i + 1).map(|s| s.to_lowercase());
                let w2 = tokens.get(i + 2).map(|s| s.to_lowercase());

                if w0 == "точка" && w1.as_deref() == Some("с") && w2.as_deref() == Some("запятой") {
                    out.push(';');
                    i += 3;
                    continue;
                }

                let two_word_punct: Option<&str> = match (w0.as_str(), w1.as_deref()) {
                    ("вопросительный", Some("знак"))
                    | ("знак", Some("вопроса"))
                    | ("question", Some("mark")) => Some("?"),
                    ("восклицательный", Some("знак"))
                    | ("знак", Some("восклицания"))
                    | ("exclamation", Some("mark")) => Some("!"),
                    ("новая", Some("строка")) | ("new", Some("line")) => Some("\n"),
                    _ => None,
                };
                if let Some(p) = two_word_punct {
                    if p == "\n" {
                        out.push('\n');
                        cap_next = auto_cap;
                    } else {
                        out.push_str(p);
                        cap_next = auto_cap;
                    }
                    i += 2;
                    continue;
                }

                let one_word_punct: Option<(&str, bool)> = match w0.as_str() {
                    "точка" | "dot" | "period" => Some((".", true)),
                    "запятая" | "comma" => Some((",", false)),
                    "двоеточие" | "colon" => Some((":", false)),
                    "semicolon" => Some((";", false)),
                    "абзац" | "paragraph" => Some(("\n", true)),
                    _ => None,
                };
                if let Some((p, ends_sentence)) = one_word_punct {
                    out.push_str(p);
                    if ends_sentence {
                        cap_next = auto_cap;
                    }
                    i += 1;
                    continue;
                }

                if !out.is_empty() && !out.ends_with('\n') {
                    out.push(' ');
                }
                let word = if cap_next {
                    cap_next = false;
                    capitalize_first(&w0)
                } else {
                    w0
                };
                out.push_str(&word);
                i += 1;
            }
            out
        }
    }
}

fn format_words(words: &[Word]) -> String {
    let mut out = String::new();
    for w in words {
        let t = w.text.trim();
        if t.is_empty() {
            continue;
        }
        if !out.is_empty() && !w.join {
            out.push(' ');
        }
        out.push_str(t);
    }
    out
}

fn apply_events(events: Vec<Event>, committed: &mut Vec<Word>, partial: &mut Vec<Word>) {
    for ev in events {
        match ev {
            Event::Commit(words) => {
                committed.extend(words);
                partial.clear();
            }
            Event::Replace(words) => {
                *committed = words;
                partial.clear();
            }
            Event::Partial { open, tail } => {
                partial.clear();
                partial.extend(open);
                partial.extend(tail);
            }
            Event::Language(_) | Event::Eou { .. } => {}
        }
    }
}

pub fn strip_trailing_keyword(text: &str, keywords_csv: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let last_clean = strip_punct_chars(words[words.len() - 1]).to_lowercase();
    if last_clean.is_empty() {
        return None;
    }

    for raw_kw in keywords_csv.split([',', ';', '|']) {
        let kw = raw_kw.trim().to_lowercase();
        if kw.is_empty() {
            continue;
        }
        let kw_words: Vec<&str> = kw.split_whitespace().collect();
        if kw_words.len() == 1 {
            if last_clean == kw_words[0] {
                let remaining = words[..words.len() - 1].join(" ");
                return Some(remaining.trim_end_matches([',', ';', ':', ' ']).to_string());
            }
        } else if kw_words.len() <= words.len() {
            let tail = &words[words.len() - kw_words.len()..];
            let matches = tail
                .iter()
                .zip(kw_words.iter())
                .all(|(w, k)| strip_punct_chars(w).to_lowercase() == *k);
            if matches {
                let remaining = words[..words.len() - kw_words.len()].join(" ");
                return Some(remaining.trim_end_matches([',', ';', ':', ' ']).to_string());
            }
        }
    }
    None
}

pub fn run_live_session<F>(
    engine: &AsrEngine,
    lang_mode: LanguageMode,
    punct: PunctuationMode,
    auto_cap: bool,
    voice_send_keywords: Option<&str>,
    rx: Receiver<AudioChunk>,
    mut on_update: F,
) -> SessionResult
where
    F: FnMut(LiveUpdate),
{
    let mut committed_words: Vec<Word> = Vec::new();
    let mut partial_words: Vec<Word> = Vec::new();

    let mut active_lang: Option<&'static str> = match lang_mode {
        LanguageMode::Ru => Some("ru"),
        LanguageMode::En => Some("en"),
        LanguageMode::Auto => {
            if engine.lid.is_some() {
                None
            } else {
                Some("ru")
            }
        }
    };

    let mut session: Option<Session<'_>> = active_lang.map(|lang| {
        Session::new(
            &engine.models,
            &[lang],
            Options {
                beam: 4,
                ..Default::default()
            },
        )
    });

    let mut pre_buf: Vec<f32> = Vec::new();
    let mut voiced_samples: usize = 0;
    let mut trailing_silence: usize = 0;

    const AUTO_VOICED_THRESHOLD: usize = 4_800;
    const AUTO_MAX_WAIT: usize = 11_200;

    let mut last_committed = String::new();
    let mut last_partial = String::new();
    let mut last_badge = lang_mode.badge().to_string();
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    while let Ok(chunk) = rx.recv() {
        let rms = chunk.rms;

        if session.is_none() {
            pre_buf.extend_from_slice(&chunk.samples);
            if rms > 0.014 {
                voiced_samples += chunk.samples.len();
                trailing_silence = 0;
            } else if voiced_samples > 0 {
                trailing_silence += chunk.samples.len();
            }

            if voiced_samples >= AUTO_VOICED_THRESHOLD
                || (voiced_samples >= 2_400 && trailing_silence >= 3_200)
                || (voiced_samples >= 2_400 && pre_buf.len() >= AUTO_MAX_WAIT)
            {
                let detected = engine.detect_ru_or_en(&pre_buf);
                active_lang = Some(detected);
                let mut s = Session::new(
                    &engine.models,
                    &[detected],
                    Options {
                        beam: 4,
                        ..Default::default()
                    },
                );
                let events = s.push(&pre_buf);
                apply_events(events, &mut committed_words, &mut partial_words);
                session = Some(s);
                pre_buf.clear();
            }
        } else if let Some(s) = session.as_mut() {
            let events = s.push(&chunk.samples);
            apply_events(events, &mut committed_words, &mut partial_words);
        }

        let committed_str = postprocess_text(&format_words(&committed_words), punct, auto_cap);
        let partial_str = postprocess_text(&format_words(&partial_words), punct, auto_cap);
        let badge = match active_lang {
            Some("ru") => "RU",
            Some("en") => "EN",
            _ => "AUTO",
        };

        let combined_live = if partial_str.is_empty() {
            committed_str.clone()
        } else if committed_str.is_empty() {
            partial_str.clone()
        } else {
            format!("{committed_str} {partial_str}")
        };
        let triggered = voice_send_keywords
            .and_then(|kw| strip_trailing_keyword(&combined_live, kw))
            .is_some();

        let text_changed = committed_str != last_committed
            || partial_str != last_partial
            || badge != last_badge;

        if triggered || text_changed || last_emit.elapsed() >= Duration::from_millis(120) {
            last_committed = committed_str.clone();
            last_partial = partial_str.clone();
            last_badge = badge.to_string();
            last_emit = Instant::now();

            on_update(LiveUpdate {
                committed: committed_str,
                partial: partial_str,
                lang_badge: badge.to_string(),
                rms,
                voice_send_triggered: triggered,
            });
        }
        if triggered {
            break;
        }
    }

    if session.is_none() && !pre_buf.is_empty() && voiced_samples >= 1_600 {
        let detected = engine.detect_ru_or_en(&pre_buf);
        active_lang = Some(detected);
        let mut s = Session::new(
            &engine.models,
            &[detected],
            Options {
                beam: 4,
                ..Default::default()
            },
        );
        let ev1 = s.push(&pre_buf);
        apply_events(ev1, &mut committed_words, &mut partial_words);
        let ev2 = s.finish();
        apply_events(ev2, &mut committed_words, &mut partial_words);
    } else if let Some(mut s) = session {
        let events = s.finish();
        apply_events(events, &mut committed_words, &mut partial_words);
    }

    let mut raw_final = format_words(&committed_words);
    if !partial_words.is_empty() {
        let tail = format_words(&partial_words);
        if !tail.is_empty() {
            if !raw_final.is_empty() {
                raw_final.push(' ');
            }
            raw_final.push_str(&tail);
        }
    }

    let mut final_text = postprocess_text(&raw_final, punct, auto_cap);
    if let Some(kw) = voice_send_keywords {
        if let Some(cleaned) = strip_trailing_keyword(&final_text, kw) {
            final_text = cleaned;
        }
    }

    SessionResult {
        text: final_text,
        lang: active_lang.unwrap_or("ru").to_uppercase(),
    }
}
