#[cfg(target_os = "linux")]
use std::io::Read;
#[cfg(target_os = "linux")]
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tokio::sync::mpsc::UnboundedSender;

use super::AudioEncoder;
use super::opus::{FRAME_SAMPLES, OpusEncoder};
use crate::connection::AudioOut;
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Tone,
    Monitor,
}

pub const BITRATE: i32 = 128_000;

pub struct Soundshare {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[cfg(target_os = "linux")]
struct Parec(Child);

#[cfg(target_os = "linux")]
impl Drop for Parec {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn tone_frame(n: u64) -> Vec<i16> {
    let mut pcm = Vec::with_capacity(FRAME_SAMPLES * 2);
    for i in 0..FRAME_SAMPLES as u64 {
        let t = (n * FRAME_SAMPLES as u64 + i) as f32 / 48_000.;
        let s = ((t * 330. * std::f32::consts::TAU).sin() * 1200.) as i16;
        pcm.extend_from_slice(&[s, s]);
    }
    pcm
}

impl Soundshare {
    pub fn start(source: Source, out: UnboundedSender<AudioOut>) -> Result<Self> {
        Self::start_on(source, None, out)
    }

    pub fn start_on(source: Source, output: Option<String>, out: UnboundedSender<AudioOut>) -> Result<Self> {
        let mut enc = OpusEncoder::new(true, BITRATE)?;
        let feed = match source {
            Source::Monitor => {
                #[cfg(target_os = "linux")]
                {
                    match Command::new("parec")
                        .args(["--device=@DEFAULT_MONITOR@", "--format=s16le", "--rate=48000", "--channels=2", "--latency-msec=20"])
                        .stdin(Stdio::null())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        Ok(child) => Feed::Parec(Parec(child)),
                        Err(e) => loopback_or(e)?,
                    }
                }
                #[cfg(not(target_os = "linux"))]
                {
                    loopback_or(std::io::Error::new(std::io::ErrorKind::NotFound, "parec is linux-only"))?
                }
            }
            Source::Tone => Feed::Tone,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let thread = std::thread::Builder::new()
            .name("phoenix-soundshare".into())
            .spawn(move || {
                let mut send = |pcm: &[i16]| {
                    let frame = if pcm.iter().all(|s| s.unsigned_abs() < 4) {
                        AudioOut::End
                    } else {
                        match enc.encode(pcm) {
                            Ok(f) => AudioOut::Frame(f),
                            Err(e) => {
                                tracing::warn!(error = %e, "soundshare opus encode failed");
                                return true;
                            }
                        }
                    };
                    out.send(frame).is_ok()
                };
                match feed {
                    #[cfg(target_os = "linux")]
                    Feed::Parec(mut parec) => {
                        let Some(mut stdout) = parec.0.stdout.take() else { return };
                        let mut buf = vec![0u8; FRAME_SAMPLES * 4];
                        while !s2.load(Ordering::Relaxed) {
                            if stdout.read_exact(&mut buf).is_err() {
                                break;
                            }
                            let pcm: Vec<i16> = buf.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                            if !send(&pcm) {
                                break;
                            }
                        }
                        drop(parec);
                    }
                    Feed::Tone => {
                        let mut next = Instant::now();
                        let mut n = 0u64;
                        while !s2.load(Ordering::Relaxed) {
                            next += Duration::from_millis(20);
                            let now = Instant::now();
                            if next > now {
                                std::thread::sleep(next - now);
                            } else {
                                next = now;
                            }
                            if !send(&tone_frame(n)) {
                                break;
                            }
                            n += 1;
                        }
                    }
                    #[cfg(feature = "audio")]
                    Feed::Loopback => loopback_loop(output.as_deref(), &s2, &mut send),
                }
            })
            .map_err(Error::Io)?;
        Ok(Self { stop, thread: Some(thread) })
    }
}

enum Feed {
    #[cfg(target_os = "linux")]
    Parec(Parec),
    Tone,
    #[cfg(feature = "audio")]
    Loopback,
}

#[cfg(feature = "audio")]
fn loopback_or(_: std::io::Error) -> Result<Feed> {
    Ok(Feed::Loopback)
}

#[cfg(not(feature = "audio"))]
fn loopback_or(e: std::io::Error) -> Result<Feed> {
    Err(Error::Encoder(format!("parec: {e}")))
}

#[cfg(feature = "audio")]
struct LoopbackGuard {
    gain: f32,
    hot_frames: u32,
    warmup_frames: u32,
}

#[cfg(feature = "audio")]
impl LoopbackGuard {
    fn new() -> Self {
        Self { gain: 0.0, hot_frames: 0, warmup_frames: 0 }
    }

    fn process(&mut self, frame: &mut [f32]) {
        if frame.is_empty() {
            return;
        }
        // Compute frame RMS and peak before limiting.
        let mut sum_sq = 0.0f32;
        let mut peak = 0.0f32;
        for &s in frame.iter() {
            let a = s.abs();
            if a > peak {
                peak = a;
            }
            sum_sq += s * s;
        }
        let rms = (sum_sq / frame.len() as f32).sqrt();

        // 1. Self-audio suppression: when Phoenix itself is playing voice/stream
        // audio on this output device, duck loopback capture smoothly so our own
        // output cannot echo back into the stream and create an infinite howl.
        let self_out = crate::audio::device::recent_output_peak();
        let mut target: f32 = if self_out > 0.02 {
            // Strong ducking while Phoenix is actively speaking/playing audio.
            0.0
        } else if self_out > 0.005 {
            0.15
        } else {
            1.0
        };

        // 2. Runaway feedback / howl protection: if sustained audio is clipping
        // or slamming near full scale, clamp gain down to protect ears.
        if peak >= 0.92 || rms >= 0.50 {
            self.hot_frames = self.hot_frames.saturating_add(1);
        } else {
            self.hot_frames = self.hot_frames.saturating_sub(1);
        }
        if self.hot_frames >= 8 {
            target = target.min(0.18);
        } else if self.hot_frames >= 4 {
            target = target.min(0.45);
        }

        // Smooth fade-in on startup (first 5 frames / 100ms) to avoid pops.
        if self.warmup_frames < 5 {
            self.warmup_frames += 1;
            target *= self.warmup_frames as f32 / 5.0;
        }

        // Fast attack (duck immediately on feedback/self-audio), gentle release.
        if target < self.gain {
            self.gain += (target - self.gain) * 0.70;
        } else {
            self.gain += (target - self.gain) * 0.12;
        }

        // 3. Apply gain + soft limiter (tanh knee above 0.60, hard ceiling 0.82).
        const CEIL: f32 = 0.82;
        const KNEE: f32 = 0.60;
        let g = self.gain;
        for s in frame.iter_mut() {
            let v = *s * g;
            let a = v.abs();
            *s = if a <= KNEE {
                v
            } else {
                let sign = if v < 0.0 { -1.0 } else { 1.0 };
                let excess = (a - KNEE) / (CEIL - KNEE);
                sign * (KNEE + (CEIL - KNEE) * excess.tanh()).min(CEIL)
            };
        }
    }
}

#[cfg(feature = "audio")]
fn loopback_loop(output: Option<&str>, stop: &AtomicBool, send: &mut dyn FnMut(&[i16]) -> bool) {
    use crate::audio::dsp::{Resampler, to_i16};
    let (tx, rx) = std::sync::mpsc::channel();
    let opened = crate::audio::device::open_loopback_for(output, tx.clone()).or_else(|| {
        std::thread::sleep(Duration::from_millis(250));
        crate::audio::device::open_loopback_for(output, tx)
    });
    let Some((stream, rate)) = opened else {
        tracing::warn!(output = ?output, "no output loopback available for stream sound");
        return;
    };
    let mut rs = Resampler::new(rate, 48_000, 2);
    let mut guard = LoopbackGuard::new();
    let mut pending: Vec<f32> = Vec::new();
    let frame_len = FRAME_SAMPLES * 2;
    let max_pending = frame_len * 5; // cap at ~100ms to prevent stale looping bursts
    while !stop.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(chunk) => {
                rs.process(&chunk, &mut pending);
                // Drain any backed-up chunks that arrived while blocked.
                while let Ok(extra) = rx.try_recv() {
                    rs.process(&extra, &mut pending);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if pending.len() > max_pending {
            let keep = frame_len * 2;
            let drop_n = ((pending.len() - keep) / 2) * 2;
            pending.drain(..drop_n);
        }
        let mut sent = 0;
        while pending.len() - sent >= frame_len {
            let slice = &mut pending[sent..sent + frame_len];
            guard.process(slice);
            if !send(&to_i16(slice)) {
                drop(stream);
                return;
            }
            sent += frame_len;
        }
        pending.drain(..sent);
    }
    drop(stream);
}

impl Drop for Soundshare {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn tone_frames_are_20ms_stereo() {
        let f = super::tone_frame(3);
        assert_eq!(f.len(), super::FRAME_SAMPLES * 2);
        assert!(f.iter().any(|s| *s != 0));
    }
}
