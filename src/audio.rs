use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::sync::mpsc::Sender;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;

pub struct AudioChunk {
    pub samples: Vec<f32>,
    pub rms: f32,
}

pub struct MicRecorder {
    _stream: Stream,
}

struct LinearResampler {
    ratio: f64, // input_rate / target_rate
    pos: f64,
    prev: f32,
    has_prev: bool,
}

impl LinearResampler {
    fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            ratio: in_rate as f64 / out_rate as f64,
            pos: 0.0,
            prev: 0.0,
            has_prev: false,
        }
    }

    fn push_mono(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if input.is_empty() {
            return;
        }
        if (self.ratio - 1.0).abs() < 1e-6 {
            out.extend_from_slice(input);
            return;
        }
        let len = input.len();
        while self.pos < len as f64 {
            let idx = self.pos.floor() as isize;
            let frac = (self.pos - idx as f64) as f32;
            let s0 = if idx < 0 {
                if self.has_prev { self.prev } else { input[0] }
            } else {
                input[idx as usize]
            };
            let s1 = if (idx + 1) < len as isize {
                input[(idx + 1) as usize]
            } else {
                input[len - 1]
            };
            out.push(s0 + (s1 - s0) * frac);
            self.pos += self.ratio;
        }
        self.pos -= len as f64;
        self.prev = input[len - 1];
        self.has_prev = true;
    }
}

fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f32 = samples.iter().map(|&s| s * s).sum();
    (sum / samples.len() as f32).sqrt().min(1.0)
}

impl MicRecorder {
    pub fn start(tx: Sender<AudioChunk>) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "Микрофон не найден".to_string())?;
        let supported = device
            .default_input_config()
            .map_err(|e| format!("Ошибка конфигурации микрофона: {e}"))?;

        let channels = supported.channels() as usize;
        if channels == 0 {
            return Err("Аудиоустройство вернуло 0 каналов".to_string());
        }
        let in_rate = supported.sample_rate().0;
        let sample_format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();

        let err_fn = |err| {
            eprintln!("Audio stream error: {err}");
        };

        let mut resampler = LinearResampler::new(in_rate, TARGET_SAMPLE_RATE);
        let mut mono_buf: Vec<f32> = Vec::with_capacity(2048);
        let mut out_buf: Vec<f32> = Vec::with_capacity(1600);
        const FLUSH_SAMPLES: usize = 1280;

        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    mono_buf.clear();
                    for frame in data.chunks(channels) {
                        let sum: f32 = frame.iter().copied().sum();
                        mono_buf.push((sum / channels as f32).clamp(-1.0, 1.0));
                    }
                    resampler.push_mono(&mono_buf, &mut out_buf);
                    if out_buf.len() >= FLUSH_SAMPLES {
                        let rms = compute_rms(&out_buf);
                        let chunk = std::mem::replace(&mut out_buf, Vec::with_capacity(FLUSH_SAMPLES * 2));
                        let _ = tx.send(AudioChunk { samples: chunk, rms });
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    mono_buf.clear();
                    for frame in data.chunks(channels) {
                        let sum: f32 = frame.iter().map(|&s| s as f32 / 32768.0).sum();
                        mono_buf.push((sum / channels as f32).clamp(-1.0, 1.0));
                    }
                    resampler.push_mono(&mono_buf, &mut out_buf);
                    if out_buf.len() >= FLUSH_SAMPLES {
                        let rms = compute_rms(&out_buf);
                        let chunk = std::mem::replace(&mut out_buf, Vec::with_capacity(FLUSH_SAMPLES * 2));
                        let _ = tx.send(AudioChunk { samples: chunk, rms });
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    mono_buf.clear();
                    for frame in data.chunks(channels) {
                        let sum: f32 = frame.iter().map(|&s| (s as f32 / 32768.0) - 1.0).sum();
                        mono_buf.push((sum / channels as f32).clamp(-1.0, 1.0));
                    }
                    resampler.push_mono(&mono_buf, &mut out_buf);
                    if out_buf.len() >= FLUSH_SAMPLES {
                        let rms = compute_rms(&out_buf);
                        let chunk = std::mem::replace(&mut out_buf, Vec::with_capacity(FLUSH_SAMPLES * 2));
                        let _ = tx.send(AudioChunk { samples: chunk, rms });
                    }
                },
                err_fn,
                None,
            ),
            other => return Err(format!("Неподдерживаемый формат аудио: {other:?}")),
        }
        .map_err(|e| format!("Не удалось открыть микрофон: {e}"))?;

        stream
            .play()
            .map_err(|e| format!("Не удалось запустить запись: {e}"))?;

        Ok(Self { _stream: stream })
    }
}
