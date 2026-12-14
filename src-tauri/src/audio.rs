use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, SampleFormat, Stream, StreamConfig, SupportedBufferSize};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;

use crate::models::{BufferSizeOption, IoSettings, MeterSnapshot};
use crate::store::ENGINE_SAMPLE_RATE;

const MIC_RING_CAPACITY: usize = ENGINE_SAMPLE_RATE as usize * 2; // 1 second stereo

#[inline]
fn store_f32(atom: &AtomicU32, val: f32) {
    atom.store(val.to_bits(), Ordering::Relaxed);
}

#[inline]
fn load_f32(atom: &AtomicU32) -> f32 {
    f32::from_bits(atom.load(Ordering::Relaxed))
}

/// Convert linear peak amplitude (0.0..=1.0+) to linear `-100.0..=0.0` meter level.
#[inline]
pub fn linear_to_neg100_linear(linear: f32) -> f32 {
    linear.clamp(0.0, 1.0) * 100.0 - 100.0
}

/// Convert linear peak amplitude (0.0..=1.0+) to dBFS clamped to `-100.0..=0.0`.
#[allow(dead_code)]
#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 1e-5 {
        -100.0
    } else {
        (20.0 * linear.log10()).clamp(-100.0, 0.0)
    }
}

/// Smooth soft-limiter to prevent harsh digital clipping when summing multiple clips.
#[inline]
fn soft_limit(x: f32) -> f32 {
    if x.abs() <= 0.85 {
        x
    } else {
        let sign = x.signum();
        let excess = x.abs() - 0.85;
        sign * (0.85 + 0.15 * (excess / (0.15 + excess)))
    }
}

/// Decay peak meter atomically so UI sees responsive peaks without missing transients.
#[inline]
fn update_peak_atomic(atom: &AtomicU32, block_peak: f32) {
    let prev = load_f32(atom);
    let next = if block_peak >= prev {
        block_peak
    } else {
        prev * 0.85
    };
    store_f32(atom, next);
}

#[derive(Clone)]
struct ActiveClip {
    id: String,
    samples_stereo: Arc<Vec<f32>>,
    total_frames: usize,
    output_cursor: f64,
    monitor_cursor: f64,
    output_done: bool,
    monitor_done: bool,
    is_preview: bool,
}

struct SharedAudioState {
    input_level: AtomicU32,
    output_mic_level: AtomicU32,
    output_clips_level: AtomicU32,
    monitor_mic_level: AtomicU32,
    monitor_clips_level: AtomicU32,

    input_peak: AtomicU32,
    output_total_peak: AtomicU32,
    output_clips_peak: AtomicU32,
    output_mic_peak: AtomicU32,
    monitor_total_peak: AtomicU32,
    monitor_clips_peak: AtomicU32,
    monitor_mic_peak: AtomicU32,

    output_active: AtomicBool,
    monitor_active: AtomicBool,
    input_active: AtomicBool,
    mirror_monitor_meters: AtomicBool,

    active_clips: Mutex<Vec<ActiveClip>>,
}

impl SharedAudioState {
    fn new(settings: &IoSettings) -> Self {
        Self {
            input_level: AtomicU32::new(settings.input_level.to_bits()),
            output_mic_level: AtomicU32::new(settings.output_mic_level.to_bits()),
            output_clips_level: AtomicU32::new(settings.output_clips_level.to_bits()),
            monitor_mic_level: AtomicU32::new(settings.monitor_mic_level.to_bits()),
            monitor_clips_level: AtomicU32::new(settings.monitor_clips_level.to_bits()),
            input_peak: AtomicU32::new(0.0f32.to_bits()),
            output_total_peak: AtomicU32::new(0.0f32.to_bits()),
            output_clips_peak: AtomicU32::new(0.0f32.to_bits()),
            output_mic_peak: AtomicU32::new(0.0f32.to_bits()),
            monitor_total_peak: AtomicU32::new(0.0f32.to_bits()),
            monitor_clips_peak: AtomicU32::new(0.0f32.to_bits()),
            monitor_mic_peak: AtomicU32::new(0.0f32.to_bits()),
            output_active: AtomicBool::new(false),
            monitor_active: AtomicBool::new(false),
            input_active: AtomicBool::new(false),
            mirror_monitor_meters: AtomicBool::new(false),
            active_clips: Mutex::new(Vec::new()),
        }
    }
}

/// Progress info for a currently playing clip.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ClipPlaybackProgress {
    pub id: String,
    pub elapsed_secs: f32,
    pub total_secs: f32,
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pv_reserved: *mut std::ffi::c_void, dw_co_init: u32) -> i32;
}

/// Real-time WASAPI audio engine managing Input, Output, and Monitor streams.
/// Streams live on a dedicated controller thread so `AudioEngine` is `Send + Sync`.
pub struct AudioEngine {
    shared: Arc<SharedAudioState>,
    rebuild_tx: mpsc::Sender<(IoSettings, Option<mpsc::SyncSender<()>>)>,
    last_error: Arc<Mutex<Option<String>>>,
}

impl AudioEngine {
    pub fn new(settings: &IoSettings) -> Self {
        let shared = Arc::new(SharedAudioState::new(settings));
        let last_error = Arc::new(Mutex::new(None));
        let (rebuild_tx, rebuild_rx) =
            mpsc::channel::<(IoSettings, Option<mpsc::SyncSender<()>>)>();

        let shared_bg = Arc::clone(&shared);
        let err_bg = Arc::clone(&last_error);
        let initial = settings.clone();
        let (init_tx, init_rx) = mpsc::sync_channel::<()>(1);

        thread::spawn(move || {
            // Initialize COM (COINIT_MULTITHREADED = 0x0) for WASAPI on this controller thread
            unsafe {
                CoInitializeEx(std::ptr::null_mut(), 0);
            }

            let mut input_stream: Option<Stream> = None;
            let mut output_stream: Option<Stream> = None;
            let mut monitor_stream: Option<Stream> = None;
            let mic_to_output_prod: Arc<Mutex<Option<ringbuf::HeapProd<f32>>>> =
                Arc::new(Mutex::new(None));
            let mic_to_monitor_prod: Arc<Mutex<Option<ringbuf::HeapProd<f32>>>> =
                Arc::new(Mutex::new(None));

            rebuild_streams_inner(
                &initial,
                &shared_bg,
                &mut input_stream,
                &mut output_stream,
                &mut monitor_stream,
                &mic_to_output_prod,
                &mic_to_monitor_prod,
                &err_bg,
            );
            let _ = init_tx.send(());

            while let Ok((new_settings, ack)) = rebuild_rx.recv() {
                rebuild_streams_inner(
                    &new_settings,
                    &shared_bg,
                    &mut input_stream,
                    &mut output_stream,
                    &mut monitor_stream,
                    &mic_to_output_prod,
                    &mic_to_monitor_prod,
                    &err_bg,
                );
                if let Some(tx) = ack {
                    let _ = tx.send(());
                }
            }
        });

        let _ = init_rx.recv();

        Self {
            shared,
            rebuild_tx,
            last_error,
        }
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|g| g.clone())
    }

    pub fn list_input_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.input_devices()
            .map(|devs| devs.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default()
    }

    pub fn list_output_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.output_devices()
            .map(|devs| devs.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default()
    }

    pub fn default_input_device_name() -> Option<String> {
        cpal::default_host()
            .default_input_device()
            .and_then(|d| d.name().ok())
    }

    pub fn default_output_device_name() -> Option<String> {
        cpal::default_host()
            .default_output_device()
            .and_then(|d| d.name().ok())
    }

    pub fn update_gains(&self, settings: &IoSettings) {
        store_f32(&self.shared.input_level, settings.input_level);
        store_f32(&self.shared.output_mic_level, settings.output_mic_level);
        store_f32(&self.shared.output_clips_level, settings.output_clips_level);
        store_f32(&self.shared.monitor_mic_level, settings.monitor_mic_level);
        store_f32(&self.shared.monitor_clips_level, settings.monitor_clips_level);
    }

    pub fn meters(&self) -> MeterSnapshot {
        MeterSnapshot {
            input_db: linear_to_neg100_linear(load_f32(&self.shared.input_peak)),
            output_total_db: linear_to_neg100_linear(load_f32(&self.shared.output_total_peak)),
            output_clips_db: linear_to_neg100_linear(load_f32(&self.shared.output_clips_peak)),
            output_mic_db: linear_to_neg100_linear(load_f32(&self.shared.output_mic_peak)),
            monitor_total_db: linear_to_neg100_linear(load_f32(&self.shared.monitor_total_peak)),
            monitor_clips_db: linear_to_neg100_linear(load_f32(&self.shared.monitor_clips_peak)),
            monitor_mic_db: linear_to_neg100_linear(load_f32(&self.shared.monitor_mic_peak)),
        }
    }

    /// Play a decoded stereo 48kHz clip. If `overlap` is false, stops other non-preview clips first.
    pub fn play_clip(&self, id: String, samples_stereo: Arc<Vec<f32>>, overlap: bool) {
        let total_frames = samples_stereo.len() / 2;
        if total_frames == 0 {
            return;
        }
        let out_active = self.shared.output_active.load(Ordering::Relaxed);
        let mon_active = self.shared.monitor_active.load(Ordering::Relaxed);
        if !out_active && !mon_active {
            return;
        }

        if let Ok(mut clips) = self.shared.active_clips.lock() {
            if !overlap {
                clips.retain(|c| c.is_preview);
            } else {
                clips.retain(|c| c.id != id);
            }
            clips.push(ActiveClip {
                id,
                samples_stereo,
                total_frames,
                output_cursor: 0.0,
                monitor_cursor: 0.0,
                output_done: !out_active,
                monitor_done: !mon_active,
                is_preview: false,
            });
        }
    }

    /// Play a preview clip (used in the Add & Trim modal). Replaces any previous preview.
    pub fn play_preview(&self, samples_stereo: Arc<Vec<f32>>) {
        let total_frames = samples_stereo.len() / 2;
        if total_frames == 0 {
            return;
        }
        let out_active = self.shared.output_active.load(Ordering::Relaxed);
        let mon_active = self.shared.monitor_active.load(Ordering::Relaxed);
        if !out_active && !mon_active {
            return;
        }

        if let Ok(mut clips) = self.shared.active_clips.lock() {
            clips.retain(|c| !c.is_preview);
            clips.push(ActiveClip {
                id: "__preview__".to_string(),
                samples_stereo,
                total_frames,
                output_cursor: 0.0,
                monitor_cursor: 0.0,
                output_done: !out_active,
                monitor_done: !mon_active,
                is_preview: true,
            });
        }
    }

    pub fn stop_clip(&self, id: &str) {
        if let Ok(mut clips) = self.shared.active_clips.lock() {
            clips.retain(|c| c.id != id);
        }
    }

    pub fn stop_preview(&self) {
        if let Ok(mut clips) = self.shared.active_clips.lock() {
            clips.retain(|c| !c.is_preview);
        }
    }

    pub fn stop_all(&self) {
        if let Ok(mut clips) = self.shared.active_clips.lock() {
            clips.clear();
        }
    }

    pub fn active_progress(&self) -> Vec<ClipPlaybackProgress> {
        let Ok(clips) = self.shared.active_clips.lock() else {
            return Vec::new();
        };
        clips
            .iter()
            .map(|c| {
                let frame = if !c.output_done {
                    c.output_cursor
                } else {
                    c.monitor_cursor
                };
                ClipPlaybackProgress {
                    id: c.id.clone(),
                    elapsed_secs: (frame as f32 / ENGINE_SAMPLE_RATE as f32).max(0.0),
                    total_secs: c.total_frames as f32 / ENGINE_SAMPLE_RATE as f32,
                }
            })
            .collect()
    }

    /// Request the audio thread to rebuild Input, Output, and Monitor WASAPI streams and wait for completion.
    pub fn rebuild_streams(&mut self, settings: &IoSettings) {
        let (tx, rx) = mpsc::sync_channel::<()>(1);
        if self.rebuild_tx.send((settings.clone(), Some(tx))).is_ok() {
            let _ = rx.recv();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_streams_inner(
    settings: &IoSettings,
    shared: &Arc<SharedAudioState>,
    input_stream: &mut Option<Stream>,
    output_stream: &mut Option<Stream>,
    monitor_stream: &mut Option<Stream>,
    mic_to_output_prod: &Arc<Mutex<Option<ringbuf::HeapProd<f32>>>>,
    mic_to_monitor_prod: &Arc<Mutex<Option<ringbuf::HeapProd<f32>>>>,
    last_error: &Arc<Mutex<Option<String>>>,
) {
    *input_stream = None;
    *output_stream = None;
    *monitor_stream = None;
    shared.input_active.store(false, Ordering::Relaxed);
    shared.output_active.store(false, Ordering::Relaxed);
    shared.monitor_active.store(false, Ordering::Relaxed);
    if let Ok(mut g) = last_error.lock() {
        *g = None;
    }

    store_f32(&shared.input_peak, 0.0);
    store_f32(&shared.output_total_peak, 0.0);
    store_f32(&shared.output_clips_peak, 0.0);
    store_f32(&shared.output_mic_peak, 0.0);
    store_f32(&shared.monitor_total_peak, 0.0);
    store_f32(&shared.monitor_clips_peak, 0.0);
    store_f32(&shared.monitor_mic_peak, 0.0);

    let rb_out = HeapRb::<f32>::new(MIC_RING_CAPACITY);
    let (out_prod, out_cons) = rb_out.split();
    let rb_mon = HeapRb::<f32>::new(MIC_RING_CAPACITY);
    let (mon_prod, mon_cons) = rb_mon.split();

    if let Ok(mut guard) = mic_to_output_prod.lock() {
        *guard = Some(out_prod);
    }
    if let Ok(mut guard) = mic_to_monitor_prod.lock() {
        *guard = Some(mon_prod);
    }

    let mut errors = Vec::new();

    // 1. Output stream
    let out_dev = find_output_device(settings.output_device.as_deref());
    let out_name = out_dev.as_ref().and_then(|d| d.name().ok());
    if let Some(ref dev) = out_dev {
        match build_output_stream(
            dev,
            Arc::clone(shared),
            out_cons,
            false,
            settings.buffer_size,
        ) {
            Ok(stream) => {
                if let Err(e) = stream.play() {
                    errors.push(format!("Output play error: {}", e));
                } else {
                    *output_stream = Some(stream);
                    shared.output_active.store(true, Ordering::Relaxed);
                }
            }
            Err(e) => errors.push(format!("Output stream error: {}", e)),
        }
    }

    // 2. Monitor stream — only open a separate stream if Monitor is a different device from Output
    let mon_dev = find_output_device(settings.monitor_device.as_deref());
    let mon_name = mon_dev.as_ref().and_then(|d| d.name().ok());
    let same_device = out_name.is_some() && out_name == mon_name;
    shared
        .mirror_monitor_meters
        .store(same_device, Ordering::Relaxed);
    if !same_device {
        if let Some(ref dev) = mon_dev {
            match build_output_stream(
                dev,
                Arc::clone(shared),
                mon_cons,
                true,
                settings.buffer_size,
            ) {
                Ok(stream) => {
                    if let Err(e) = stream.play() {
                        errors.push(format!("Monitor play error: {}", e));
                    } else {
                        *monitor_stream = Some(stream);
                        shared.monitor_active.store(true, Ordering::Relaxed);
                    }
                }
                Err(e) => errors.push(format!("Monitor stream error: {}", e)),
            }
        }
    }

    // 3. Input (Mic) stream
    if let Some(dev) = find_input_device(settings.input_device.as_deref()) {
        match build_input_stream(
            &dev,
            Arc::clone(shared),
            Arc::clone(mic_to_output_prod),
            Arc::clone(mic_to_monitor_prod),
            settings.buffer_size,
        ) {
            Ok(stream) => {
                if let Err(e) = stream.play() {
                    errors.push(format!("Input play error: {}", e));
                } else {
                    *input_stream = Some(stream);
                    shared.input_active.store(true, Ordering::Relaxed);
                }
            }
            Err(e) => errors.push(format!("Input stream error: {}", e)),
        }
    }

    if !errors.is_empty() {
        if let Ok(mut g) = last_error.lock() {
            *g = Some(errors.join(" | "));
        }
    }
}

fn find_input_device(name: Option<&str>) -> Option<Device> {
    let host = cpal::default_host();
    if let Some(target) = name {
        if let Ok(mut devs) = host.input_devices() {
            if let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(target)) {
                return Some(found);
            }
        }
    }
    host.default_input_device()
}

fn find_output_device(name: Option<&str>) -> Option<Device> {
    let host = cpal::default_host();
    if let Some(target) = name {
        if let Ok(mut devs) = host.output_devices() {
            if let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(target)) {
                return Some(found);
            }
        }
    }
    host.default_output_device()
}

fn resolve_buffer_size(
    supported: &cpal::SupportedStreamConfig,
    choice: BufferSizeOption,
) -> BufferSize {
    let Some(target) = choice.fixed_frames() else {
        return BufferSize::Default;
    };
    match supported.buffer_size() {
        SupportedBufferSize::Range { min, max } => {
            BufferSize::Fixed(target.clamp(*min, *max))
        }
        SupportedBufferSize::Unknown => BufferSize::Default,
    }
}

fn build_input_stream(
    device: &Device,
    shared: Arc<SharedAudioState>,
    out_prod_arc: Arc<Mutex<Option<ringbuf::HeapProd<f32>>>>,
    mon_prod_arc: Arc<Mutex<Option<ringbuf::HeapProd<f32>>>>,
    buffer_choice: BufferSizeOption,
) -> Result<Stream, String> {
    let supported = device
        .default_input_config()
        .map_err(|e| format!("No default input config: {}", e))?;
    let channels = supported.channels() as usize;
    let device_rate = supported.sample_rate().0;
    let sample_format = supported.sample_format();
    let buf_size = resolve_buffer_size(&supported, buffer_choice);
    let mut config: StreamConfig = supported.into();
    config.buffer_size = buf_size;

    let err_fn = |err| eprintln!("WASAPI input stream error: {}", err);

    let mut stereo_scratch = Vec::with_capacity(8192);
    let mut conv_scratch = Vec::with_capacity(8192);
    let mut phase = 0.0f64;
    let ratio = device_rate as f64 / ENGINE_SAMPLE_RATE as f64;

    let mut process_f32_input = move |data: &[f32]| {
        let gain = load_f32(&shared.input_level);
        let mut peak = 0.0f32;
        let in_frames = data.len() / channels.max(1);
        if in_frames == 0 {
            return;
        }

        stereo_scratch.clear();
        while phase < in_frames as f64 {
            let i0 = phase.floor() as usize;
            let i1 = (i0 + 1).min(in_frames - 1);
            let frac = (phase - i0 as f64) as f32;

            let base0 = i0 * channels;
            let base1 = i1 * channels;
            let (l, r) = if channels == 1 {
                let s = (data[base0] + (data[base1] - data[base0]) * frac) * gain;
                (s, s)
            } else {
                let l = (data[base0] + (data[base1] - data[base0]) * frac) * gain;
                let r = (data[base0 + 1] + (data[base1 + 1] - data[base0 + 1]) * frac) * gain;
                (l, r)
            };
            peak = peak.max(l.abs().max(r.abs()));
            stereo_scratch.push(l);
            stereo_scratch.push(r);
            phase += ratio;
        }
        phase -= in_frames as f64;

        update_peak_atomic(&shared.input_peak, peak);

        if shared.output_active.load(Ordering::Relaxed) {
            if let Ok(mut guard) = out_prod_arc.try_lock() {
                if let Some(prod) = guard.as_mut() {
                    if prod.vacant_len() >= stereo_scratch.len() {
                        prod.push_slice(&stereo_scratch);
                    }
                }
            }
        }

        if shared.monitor_active.load(Ordering::Relaxed) {
            if let Ok(mut guard) = mon_prod_arc.try_lock() {
                if let Some(prod) = guard.as_mut() {
                    if prod.vacant_len() >= stereo_scratch.len() {
                        prod.push_slice(&stereo_scratch);
                    }
                }
            }
        }
    };

    let stream = match sample_format {
        SampleFormat::F32 => device
            .build_input_stream(
                &config,
                move |data: &[f32], _| process_f32_input(data),
                err_fn,
                None,
            )
            .map_err(|e| e.to_string())?,
        SampleFormat::I16 => device
            .build_input_stream(
                &config,
                move |data: &[i16], _| {
                    conv_scratch.clear();
                    conv_scratch.extend(data.iter().map(|&s| s as f32 / i16::MAX as f32));
                    process_f32_input(&conv_scratch);
                },
                err_fn,
                None,
            )
            .map_err(|e| e.to_string())?,
        SampleFormat::U16 => device
            .build_input_stream(
                &config,
                move |data: &[u16], _| {
                    conv_scratch.clear();
                    conv_scratch
                        .extend(data.iter().map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0));
                    process_f32_input(&conv_scratch);
                },
                err_fn,
                None,
            )
            .map_err(|e| e.to_string())?,
        other => return Err(format!("Unsupported input sample format: {:?}", other)),
    };

    Ok(stream)
}

fn build_output_stream(
    device: &Device,
    shared: Arc<SharedAudioState>,
    mut mic_cons: ringbuf::HeapCons<f32>,
    is_monitor: bool,
    buffer_choice: BufferSizeOption,
) -> Result<Stream, String> {
    let supported = device
        .default_output_config()
        .map_err(|e| format!("No default output config: {}", e))?;
    let channels = supported.channels() as usize;
    let device_rate = supported.sample_rate().0;
    let sample_format = supported.sample_format();
    let buf_size = resolve_buffer_size(&supported, buffer_choice);
    let mut config: StreamConfig = supported.into();
    config.buffer_size = buf_size;
    let jitter_target_frames = buffer_choice.jitter_frames();

    let err_fn = move |err| {
        eprintln!(
            "WASAPI {} stream error: {}",
            if is_monitor { "monitor" } else { "output" },
            err
        );
    };

    let mut mixed_scratch = Vec::with_capacity(8192);
    let mut mic_scratch = Vec::with_capacity(8192);
    let mut mic_primed = false;
    let mut last_mic_l = 0.0f32;
    let mut last_mic_r = 0.0f32;
    let step_48k = ENGINE_SAMPLE_RATE as f64 / device_rate as f64;

    let mut mix_block = move |out_frames: usize, write_out: &mut dyn FnMut(&[f32])| {
        mixed_scratch.resize(out_frames * 2, 0.0);

        let (mic_gain, clips_gain) = if is_monitor {
            (
                load_f32(&shared.monitor_mic_level),
                load_f32(&shared.monitor_clips_level),
            )
        } else {
            (
                load_f32(&shared.output_mic_level),
                load_f32(&shared.output_clips_level),
            )
        };

        let mut peak_total = 0.0f32;
        let mut peak_clips = 0.0f32;
        let mut peak_mic = 0.0f32;

        // Jitter-buffered mic read: wait until jitter_target_frames are queued before draining
        let needed_mic_frames = ((out_frames as f64) * step_48k).ceil() as usize;
        let available_mic_frames = mic_cons.occupied_len() / 2;

        mic_scratch.resize(needed_mic_frames * 2, 0.0);
        if !mic_primed {
            if available_mic_frames >= jitter_target_frames.max(needed_mic_frames) {
                mic_primed = true;
            }
        }

        if mic_primed {
            // Drain excess if latency drifted > 3x target
            let max_frames = (jitter_target_frames * 3).max(needed_mic_frames * 3);
            if available_mic_frames > max_frames {
                let drop_frames = available_mic_frames - jitter_target_frames;
                mic_cons.skip(drop_frames * 2);
            }

            let avail_samples = mic_cons.occupied_len();
            let to_read = avail_samples.min(mic_scratch.len());
            if to_read > 0 {
                mic_cons.pop_slice(&mut mic_scratch[..to_read]);
                if to_read >= 2 {
                    last_mic_l = mic_scratch[to_read - 2];
                    last_mic_r = mic_scratch[to_read - 1];
                }
            }
            // Smoothly decay any trailing underrun samples instead of hard zero-chop
            if to_read < mic_scratch.len() {
                for pair in mic_scratch[to_read..].chunks_exact_mut(2) {
                    last_mic_l *= 0.9;
                    last_mic_r *= 0.9;
                    pair[0] = last_mic_l;
                    pair[1] = last_mic_r;
                }
                if to_read == 0 {
                    mic_primed = false;
                }
            }
        } else {
            mic_scratch.fill(0.0);
        }

        // Lock active clips (UI only holds this for microseconds)
        let mut clips_guard = shared.active_clips.lock().ok();
        for frame_idx in 0..out_frames {
            let src_mic_frame = ((frame_idx as f64 * step_48k).floor() as usize)
                .min(needed_mic_frames.saturating_sub(1));
            let mic_l = mic_scratch[src_mic_frame * 2] * mic_gain;
            let mic_r = mic_scratch[src_mic_frame * 2 + 1] * mic_gain;

            let mut clip_l = 0.0f32;
            let mut clip_r = 0.0f32;

            if let Some(ref mut clips) = clips_guard {
                for clip in clips.iter_mut() {
                    let done = if is_monitor {
                        clip.monitor_done
                    } else {
                        clip.output_done
                    };
                    if done {
                        continue;
                    }

                    let cursor = if is_monitor {
                        &mut clip.monitor_cursor
                    } else {
                        &mut clip.output_cursor
                    };

                    let pos = *cursor;
                    let i0 = pos.floor() as usize;
                    if i0 >= clip.total_frames {
                        if is_monitor {
                            clip.monitor_done = true;
                        } else {
                            clip.output_done = true;
                        }
                        continue;
                    }
                    let i1 = (i0 + 1).min(clip.total_frames - 1);
                    let frac = (pos - i0 as f64) as f32;

                    let l0 = clip.samples_stereo[i0 * 2];
                    let r0 = clip.samples_stereo[i0 * 2 + 1];
                    let l1 = clip.samples_stereo[i1 * 2];
                    let r1 = clip.samples_stereo[i1 * 2 + 1];

                    clip_l += (l0 + (l1 - l0) * frac) * clips_gain;
                    clip_r += (r0 + (r1 - r0) * frac) * clips_gain;

                    *cursor += step_48k;
                }
            }

            let tot_l = soft_limit(mic_l + clip_l);
            let tot_r = soft_limit(mic_r + clip_r);

            peak_mic = peak_mic.max(mic_l.abs().max(mic_r.abs()));
            peak_clips = peak_clips.max(clip_l.abs().max(clip_r.abs()));
            peak_total = peak_total.max(tot_l.abs().max(tot_r.abs()));

            mixed_scratch[frame_idx * 2] = tot_l;
            mixed_scratch[frame_idx * 2 + 1] = tot_r;
        }

        if let Some(ref mut clips) = clips_guard {
            clips.retain(|c| !(c.output_done && c.monitor_done));
        }

        if is_monitor {
            update_peak_atomic(&shared.monitor_total_peak, peak_total);
            update_peak_atomic(&shared.monitor_clips_peak, peak_clips);
            update_peak_atomic(&shared.monitor_mic_peak, peak_mic);
        } else {
            update_peak_atomic(&shared.output_total_peak, peak_total);
            update_peak_atomic(&shared.output_clips_peak, peak_clips);
            update_peak_atomic(&shared.output_mic_peak, peak_mic);
            if shared.mirror_monitor_meters.load(Ordering::Relaxed) {
                let m_mic = peak_mic * load_f32(&shared.monitor_mic_level);
                let m_clips = peak_clips * load_f32(&shared.monitor_clips_level);
                let m_total = (m_mic + m_clips).min(1.0);
                update_peak_atomic(&shared.monitor_total_peak, m_total);
                update_peak_atomic(&shared.monitor_clips_peak, m_clips);
                update_peak_atomic(&shared.monitor_mic_peak, m_mic);
            }
        }

        write_out(&mixed_scratch[..out_frames * 2]);
    };

    let stream = match sample_format {
        SampleFormat::F32 => device
            .build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    let out_frames = data.len() / channels.max(1);
                    mix_block(out_frames, &mut |stereo| {
                        write_stereo_to_f32_out(stereo, data, channels);
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| e.to_string())?,
        SampleFormat::I16 => device
            .build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    let out_frames = data.len() / channels.max(1);
                    mix_block(out_frames, &mut |stereo| {
                        write_stereo_to_i16_out(stereo, data, channels);
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| e.to_string())?,
        SampleFormat::U16 => device
            .build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    let out_frames = data.len() / channels.max(1);
                    mix_block(out_frames, &mut |stereo| {
                        write_stereo_to_u16_out(stereo, data, channels);
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| e.to_string())?,
        other => return Err(format!("Unsupported output sample format: {:?}", other)),
    };

    Ok(stream)
}

fn write_stereo_to_f32_out(stereo: &[f32], out: &mut [f32], channels: usize) {
    for (i, frame) in out.chunks_exact_mut(channels).enumerate() {
        let l = stereo[i * 2];
        let r = stereo[i * 2 + 1];
        if channels == 1 {
            frame[0] = (l + r) * 0.5;
        } else {
            frame[0] = l;
            frame[1] = r;
            for ch in frame.iter_mut().skip(2) {
                *ch = 0.0;
            }
        }
    }
}

fn write_stereo_to_i16_out(stereo: &[f32], out: &mut [i16], channels: usize) {
    for (i, frame) in out.chunks_exact_mut(channels).enumerate() {
        let l = (stereo[i * 2].clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        let r = (stereo[i * 2 + 1].clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        if channels == 1 {
            let m = (((stereo[i * 2] + stereo[i * 2 + 1]) * 0.5).clamp(-1.0, 1.0)
                * i16::MAX as f32) as i16;
            frame[0] = m;
        } else {
            frame[0] = l;
            frame[1] = r;
            for ch in frame.iter_mut().skip(2) {
                *ch = 0;
            }
        }
    }
}

fn write_stereo_to_u16_out(stereo: &[f32], out: &mut [u16], channels: usize) {
    let to_u16 = |s: f32| -> u16 { ((s.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16 };
    for (i, frame) in out.chunks_exact_mut(channels).enumerate() {
        if channels == 1 {
            frame[0] = to_u16((stereo[i * 2] + stereo[i * 2 + 1]) * 0.5);
        } else {
            frame[0] = to_u16(stereo[i * 2]);
            frame[1] = to_u16(stereo[i * 2 + 1]);
            for ch in frame.iter_mut().skip(2) {
                *ch = u16::MAX / 2;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_to_db_bounds() {
        assert_eq!(linear_to_db(0.0), -100.0);
        assert_eq!(linear_to_db(1e-6), -100.0);
        assert!((linear_to_db(1.0) - 0.0).abs() < 0.001);
        assert!((linear_to_db(0.5) - (-6.0206)).abs() < 0.01);
        assert_eq!(linear_to_db(2.0), 0.0);
    }
}
