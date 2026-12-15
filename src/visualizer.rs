use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};

pub const NUM_BARS: usize = 16;
const FFT_SIZE: usize = 256;

#[derive(Clone)]
pub struct VisTuning {
    /// 0.0..0.95 — smoothing factor (higher = smoother/slower decay)
    pub smoothing_bits: Arc<AtomicU32>,
    /// 0.0..0.5 — low frequency cutoff ratio
    pub low_freq_bits: Arc<AtomicU32>,
    /// 0.2..1.0 — high frequency cutoff ratio
    pub high_freq_bits: Arc<AtomicU32>,
}

impl VisTuning {
    fn new() -> Self {
        Self {
            smoothing_bits: Arc::new(AtomicU32::new(0.75f32.to_bits())),
            low_freq_bits: Arc::new(AtomicU32::new(0.02f32.to_bits())),
            high_freq_bits: Arc::new(AtomicU32::new(0.65f32.to_bits())),
        }
    }
    pub fn set(&self, smoothing: f32, low_freq: f32, high_freq: f32) {
        self.smoothing_bits
            .store(smoothing.clamp(0.15, 0.94).to_bits(), Ordering::Relaxed);
        self.low_freq_bits
            .store(low_freq.clamp(0.01, 0.45).to_bits(), Ordering::Relaxed);
        self.high_freq_bits
            .store(high_freq.clamp(0.20, 1.0).to_bits(), Ordering::Relaxed);
    }
    fn get(&self) -> (f32, f32, f32) {
        (
            f32::from_bits(self.smoothing_bits.load(Ordering::Relaxed)),
            f32::from_bits(self.low_freq_bits.load(Ordering::Relaxed)),
            f32::from_bits(self.high_freq_bits.load(Ordering::Relaxed)),
        )
    }
}

pub struct AudioVisualizer {
    pub bars: Arc<Mutex<[f32; NUM_BARS]>>,
    pub active: Arc<AtomicBool>,
    pub tuning: VisTuning,
}

impl AudioVisualizer {
    pub fn start() -> Self {
        let bars = Arc::new(Mutex::new([0.0f32; NUM_BARS]));
        let active = Arc::new(AtomicBool::new(false));
        let tuning = VisTuning::new();

        let bars_bg = Arc::clone(&bars);
        let active_bg = Arc::clone(&active);
        let tuning_bg = tuning.clone();

        thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            visualizer_loop(bars_bg, active_bg, tuning_bg);
            unsafe {
                CoUninitialize();
            }
        });

        Self {
            bars,
            active,
            tuning,
        }
    }

    pub fn set_active(&self, on: bool) {
        self.active.store(on, Ordering::Relaxed);
    }

    pub fn set_tuning(&self, smoothing: f32, low_freq: f32, high_freq: f32) {
        self.tuning.set(smoothing, low_freq, high_freq);
    }

    pub fn snapshot(&self) -> [f32; NUM_BARS] {
        self.bars.lock().map(|g| *g).unwrap_or([0.0; NUM_BARS])
    }
}

fn visualizer_loop(bars: Arc<Mutex<[f32; NUM_BARS]>>, active: Arc<AtomicBool>, tuning: VisTuning) {
    let mut smooth = [0.0f32; NUM_BARS];

    loop {
        if !active.load(Ordering::Relaxed) {
            let mut any = false;
            for v in &mut smooth {
                *v *= 0.72;
                if *v < 0.005 {
                    *v = 0.0;
                } else {
                    any = true;
                }
            }
            if let Ok(mut g) = bars.lock() {
                *g = smooth;
            }
            thread::sleep(Duration::from_millis(if any { 25 } else { 200 }));
            continue;
        }

        if let Err(_) = run_wasapi_session(&bars, &active, &tuning, &mut smooth) {
            thread::sleep(Duration::from_secs(1));
        }
    }
}

fn run_wasapi_session(
    bars: &Arc<Mutex<[f32; NUM_BARS]>>,
    active: &Arc<AtomicBool>,
    tuning: &VisTuning,
    smooth: &mut [f32; NUM_BARS],
) -> windows::core::Result<()> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let audio_client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;

        let mix_fmt_ptr: *mut WAVEFORMATEX = audio_client.GetMixFormat()?;
        if mix_fmt_ptr.is_null() {
            return Ok(());
        }
        let channels = (*mix_fmt_ptr).nChannels.max(1) as usize;
        let bits = (*mix_fmt_ptr).wBitsPerSample;
        let format_tag = (*mix_fmt_ptr).wFormatTag;

        let init_res = audio_client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            200_000, // 20ms buffer
            0,
            mix_fmt_ptr,
            None,
        );
        CoTaskMemFree(Some(mix_fmt_ptr as *const _));
        init_res?;

        let capture: IAudioCaptureClient = audio_client.GetService()?;
        audio_client.Start()?;

        let mut ring = [0.0f32; FFT_SIZE];
        let mut ring_pos = 0usize;

        while active.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(16));

            let mut got_samples = false;
            loop {
                let pkt_len = match capture.GetNextPacketSize() {
                    Ok(n) => n,
                    Err(_) => break,
                };
                if pkt_len == 0 {
                    break;
                }

                let mut data_ptr: *mut u8 = std::ptr::null_mut();
                let mut num_frames: u32 = 0;
                let mut flags: u32 = 0;
                if capture
                    .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                    .is_err()
                {
                    break;
                }

                if !data_ptr.is_null() && num_frames > 0 {
                    let is_silent = (flags & 0x2) != 0; // AUDCLNT_BUFFERFLAGS_SILENT
                    if is_silent {
                        for _ in 0..num_frames {
                            ring[ring_pos] = 0.0;
                            ring_pos = (ring_pos + 1) % FFT_SIZE;
                        }
                    } else if bits == 32 && (format_tag == 3 || format_tag == 0xFFFE) {
                        let f32_slice = std::slice::from_raw_parts(
                            data_ptr as *const f32,
                            (num_frames as usize) * channels,
                        );
                        for frame in f32_slice.chunks_exact(channels) {
                            let mono = frame.iter().sum::<f32>() / (channels as f32);
                            ring[ring_pos] = mono;
                            ring_pos = (ring_pos + 1) % FFT_SIZE;
                        }
                    } else if bits == 16 {
                        let i16_slice = std::slice::from_raw_parts(
                            data_ptr as *const i16,
                            (num_frames as usize) * channels,
                        );
                        for frame in i16_slice.chunks_exact(channels) {
                            let mono = frame.iter().map(|&s| s as f32 / 32768.0).sum::<f32>()
                                / (channels as f32);
                            ring[ring_pos] = mono;
                            ring_pos = (ring_pos + 1) % FFT_SIZE;
                        }
                    }
                    got_samples = true;
                }

                let _ = capture.ReleaseBuffer(num_frames);
            }

            if got_samples {
                let (sm_val, lo_f, hi_f) = tuning.get();
                let spectrum = compute_bars(&ring, ring_pos, lo_f, hi_f);
                let attack = (1.0 - sm_val * 0.65).clamp(0.12, 0.85);
                let decay = sm_val.clamp(0.20, 0.94);
                for i in 0..NUM_BARS {
                    let target = spectrum[i];
                    if target > smooth[i] {
                        smooth[i] = smooth[i] * (1.0 - attack) + target * attack;
                    } else {
                        smooth[i] = smooth[i] * decay + target * (1.0 - decay);
                    }
                }
            } else {
                for v in smooth.iter_mut() {
                    *v *= 0.85;
                }
            }

            if let Ok(mut g) = bars.lock() {
                *g = *smooth;
            }
        }

        let _ = audio_client.Stop();
        Ok(())
    }
}

fn compute_bars(
    ring: &[f32; FFT_SIZE],
    ring_pos: usize,
    low_freq: f32,
    high_freq: f32,
) -> [f32; NUM_BARS] {
    let mut re = [0.0f32; FFT_SIZE];
    let mut im = [0.0f32; FFT_SIZE];

    // Copy ring with Hann window
    for i in 0..FFT_SIZE {
        let sample = ring[(ring_pos + i) % FFT_SIZE];
        let w = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
        re[i] = sample * w;
    }

    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..FFT_SIZE {
        let mut bit = FFT_SIZE >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Cooley-Tukey radix-2 FFT
    let mut len = 2usize;
    while len <= FFT_SIZE {
        let ang = -2.0 * PI / (len as f32);
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let half = len >> 1;
        let mut i = 0;
        while i < FFT_SIZE {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            i += len;
        }
        len <<= 1;
    }

    // Map positive frequency bins logarithmically within [low_freq..high_freq] into NUM_BARS
    let mut out = [0.0f32; NUM_BARS];
    let half_bins = (FFT_SIZE / 2) as f32;
    let min_b = (low_freq * half_bins).max(1.0);
    let max_b = (high_freq * half_bins).max(min_b + NUM_BARS as f32);
    let ratio = (max_b / min_b).max(1.1);
    for b in 0..NUM_BARS {
        let t0 = b as f32 / NUM_BARS as f32;
        let t1 = (b + 1) as f32 / NUM_BARS as f32;
        let lo = (min_b * ratio.powf(t0)).floor() as usize;
        let hi = (min_b * ratio.powf(t1)).ceil() as usize;
        let lo = lo.clamp(1, FFT_SIZE / 2 - 1);
        let hi = hi.clamp(lo + 1, FFT_SIZE / 2);

        let mut peak = 0.0f32;
        for bin in lo..hi {
            let mag = (re[bin] * re[bin] + im[bin] * im[bin]).sqrt() / (FFT_SIZE as f32 * 0.25);
            if mag > peak {
                peak = mag;
            }
        }
        // Perceptual boost & clamp to [0, 1]
        out[b] = (peak.powf(0.65) * 1.8).clamp(0.0, 1.0);
    }
    out
}
