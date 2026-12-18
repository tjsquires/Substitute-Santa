//! Real 3D sound (HRTF) for positioned sounds: OpenAL Soft beside Hearken's own backend.
//!
//! Taken from Pick Me Up (its src/hrtf.rs), where it's proven. Changes here: clips
//! are Ogg Vorbis, FLAC or WAV, not only WAV, and `HRTF_ACTIVE` tells the game
//! whether real 3D is on, so it can stop faking direction itself.
//!
//! Why: the player's headphones get HRTF from OpenAL Soft — the 3D Pick Me Up has,
//! which the player likes. Hearken's own placement is pan,
//! distance and a low-pass for sounds behind you; that kind of filtering was rejected
//! as "muffled" (2026-06). Hearken lets a game supply its sound backend
//! (`Game::audio_backend`), so this one sends every POSITIONED sound file (its mix
//! carries `relative`, the sound's place around the listener) to OpenAL Soft, and
//! everything else — menus, synth voices, radio, the player's own engine — to Kira,
//! exactly as Hearken would have.
//!
//! OpenAL Soft is loaded at run time. If it isn't there, every sound goes to Kira: no
//! HRTF, but the game still plays.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use hearken::audio::{
    Backend, BackendError, Channel, KiraBackend, LoopRegion, Mix, Ramps, Source, Vec3,
};

type ALuint = u32;
type ALint = i32;
type ALenum = i32;
type ALsizei = i32;

const AL_NONE: ALenum = 0;
const AL_PITCH: ALenum = 0x1003;
const AL_POSITION: ALenum = 0x1004;
const AL_LOOPING: ALenum = 0x1007;
const AL_BUFFER: ALenum = 0x1009;
const AL_GAIN: ALenum = 0x100A;
const AL_SOURCE_STATE: ALenum = 0x1010;
const AL_PLAYING: ALint = 0x1012;
const AL_PAUSED: ALint = 0x1013;
const AL_SEC_OFFSET: ALenum = 0x1024;
const AL_FORMAT_MONO16: ALenum = 0x1101;
const AL_SOURCE_SPATIALIZE_SOFT: ALenum = 0x1214;
const ALC_HRTF_SOFT: c_int = 0x1992;
const ALC_HRTF_STATUS_SOFT: c_int = 0x1993;

/// Whether new positioned sounds go through HRTF (an A/B switch for listening tests;
/// sounds already playing keep the path they started on).
pub static HRTF_WANTED: AtomicBool = AtomicBool::new(true);

/// Sounds under these keys are world sounds: through HRTF even before their first
/// position arrives (a loop started at a chosen point gets its position next frame).
pub const WORLD_KEY_PREFIXES: &[&str] = &[];

/// Positioned sounds really are going through HRTF: set once the backend opens.
pub static HRTF_ACTIVE: AtomicBool = AtomicBool::new(false);

fn is_world(key: &str, mix: &Mix) -> bool {
    mix.relative.is_some() || WORLD_KEY_PREFIXES.iter().any(|p| key.starts_with(p))
}

/// OpenAL channels live in their own id space so they never collide with Kira's.
const AL_CHANNEL: Channel = 1 << 62;

/// Where OpenAL Soft might be: beside the game (a release ships it there), then the
/// usual system names. Never Apple's own OpenAL framework, which has no HRTF.
fn library_candidates() -> Vec<std::path::PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["soft_oal.dll", "OpenAL32.dll"]
    } else if cfg!(target_os = "macos") {
        &["libopenal.1.dylib", "libopenal.dylib"]
    } else {
        &["libopenal.so.1", "libopenal.so"]
    };
    let mut out = Vec::new();
    if let Ok(p) = std::env::var("SANTA_OPENAL") {
        out.push(p.into());
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_owned())) {
        out.extend(names.iter().map(|n| dir.join(n)));
        // a Mac app's included files land in Contents/Resources, beside Contents/MacOS
        if cfg!(target_os = "macos") {
            out.extend(names.iter().map(|n| dir.join("../Resources").join(n)));
        }
    }
    if cfg!(target_os = "macos") {
        for prefix in ["/opt/homebrew/opt/openal-soft/lib", "/usr/local/opt/openal-soft/lib"] {
            out.push(std::path::Path::new(prefix).join("libopenal.1.dylib"));
        }
    }
    out.extend(names.iter().map(|n| n.into()));
    out
}

/// A clip's samples (interleaved, -1..1), channel count and sample rate:
/// Ogg Vorbis, FLAC or WAV, by its first bytes.
fn decode(bytes: &[u8]) -> Result<(Vec<f32>, usize, u32), String> {
    if bytes.starts_with(b"OggS") {
        let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let ch = r.ident_hdr.audio_channels.max(1) as usize;
        let rate = r.ident_hdr.audio_sample_rate;
        let mut out = Vec::new();
        while let Some(p) = r.read_dec_packet_itl().map_err(|e| e.to_string())? {
            out.extend(p.into_iter().map(|s| s as f32 / 32768.0));
        }
        Ok((out, ch, rate))
    } else if bytes.starts_with(b"fLaC") {
        let mut r = claxon::FlacReader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let info = r.streaminfo();
        let scale = 1.0 / (1u64 << (info.bits_per_sample - 1)) as f32;
        let out: Vec<f32> = r.samples().filter_map(Result::ok).map(|s| s as f32 * scale).collect();
        Ok((out, info.channels.max(1) as usize, info.sample_rate))
    } else {
        let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let spec = reader.spec();
        let samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => reader.samples::<f32>().filter_map(Result::ok).collect(),
            hound::SampleFormat::Int => {
                let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
                reader.samples::<i32>().filter_map(Result::ok).map(|s| s as f32 * scale).collect()
            }
        };
        Ok((samples, spec.channels.max(1) as usize, spec.sample_rate))
    }
}

/// The OpenAL entry points this backend uses, loaded from the library.
struct Al {
    _lib: libloading::Library,
    alc_open_device: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    alc_create_context: unsafe extern "C" fn(*mut c_void, *const c_int) -> *mut c_void,
    alc_make_context_current: unsafe extern "C" fn(*mut c_void) -> u8,
    alc_destroy_context: unsafe extern "C" fn(*mut c_void),
    alc_close_device: unsafe extern "C" fn(*mut c_void) -> u8,
    alc_get_integerv: unsafe extern "C" fn(*mut c_void, c_int, ALsizei, *mut c_int),
    al_distance_model: unsafe extern "C" fn(ALenum),
    al_gen_sources: unsafe extern "C" fn(ALsizei, *mut ALuint),
    al_delete_sources: unsafe extern "C" fn(ALsizei, *const ALuint),
    al_gen_buffers: unsafe extern "C" fn(ALsizei, *mut ALuint),
    al_delete_buffers: unsafe extern "C" fn(ALsizei, *const ALuint),
    al_buffer_data: unsafe extern "C" fn(ALuint, ALenum, *const c_void, ALsizei, ALsizei),
    al_sourcei: unsafe extern "C" fn(ALuint, ALenum, ALint),
    al_sourcef: unsafe extern "C" fn(ALuint, ALenum, f32),
    al_source3f: unsafe extern "C" fn(ALuint, ALenum, f32, f32, f32),
    al_source_play: unsafe extern "C" fn(ALuint),
    al_source_pause: unsafe extern "C" fn(ALuint),
    al_source_stop: unsafe extern "C" fn(ALuint),
    al_get_sourcei: unsafe extern "C" fn(ALuint, ALenum, *mut ALint),
}

impl Al {
    fn load() -> Result<Al, String> {
        let mut tried = Vec::new();
        for path in library_candidates() {
            // SAFETY: loading OpenAL Soft runs only its own initialisers.
            let lib = match unsafe { libloading::Library::new(&path) } {
                Ok(lib) => lib,
                Err(_) => {
                    tried.push(path.display().to_string());
                    continue;
                }
            };
            macro_rules! sym {
                ($name:literal) => {
                    // SAFETY: each symbol is the OpenAL 1.1 function of that name, with
                    // the signature declared in the struct field it fills.
                    unsafe { *lib.get(concat!($name, "\0").as_bytes()).map_err(|e| e.to_string())? }
                };
            }
            return Ok(Al {
                alc_open_device: sym!("alcOpenDevice"),
                alc_create_context: sym!("alcCreateContext"),
                alc_make_context_current: sym!("alcMakeContextCurrent"),
                alc_destroy_context: sym!("alcDestroyContext"),
                alc_close_device: sym!("alcCloseDevice"),
                alc_get_integerv: sym!("alcGetIntegerv"),
                al_distance_model: sym!("alDistanceModel"),
                al_gen_sources: sym!("alGenSources"),
                al_delete_sources: sym!("alDeleteSources"),
                al_gen_buffers: sym!("alGenBuffers"),
                al_delete_buffers: sym!("alDeleteBuffers"),
                al_buffer_data: sym!("alBufferData"),
                al_sourcei: sym!("alSourcei"),
                al_sourcef: sym!("alSourcef"),
                al_source3f: sym!("alSource3f"),
                al_source_play: sym!("alSourcePlay"),
                al_source_pause: sym!("alSourcePause"),
                al_source_stop: sym!("alSourceStop"),
                al_get_sourcei: sym!("alGetSourcei"),
                _lib: lib,
            });
        }
        Err(format!("OpenAL Soft not found (tried {})", tried.join(", ")))
    }
}

/// One positioned sound playing through OpenAL.
struct AlChan {
    src: ALuint,
    gain: f32,
    target: f32,
    rate: f32, // gain change per second while ramping
    stopping: bool,
    paused: bool,
    len_s: f64,
}

struct AlSide {
    al: Al,
    device: *mut c_void,
    context: *mut c_void,
    hrtf: bool,
    buffers: HashMap<String, (ALuint, f64)>, // clip key -> (mono buffer, seconds)
    chans: HashMap<Channel, AlChan>,
    next: Channel,
}

impl AlSide {
    fn open() -> Result<AlSide, String> {
        let al = Al::load()?;
        // SAFETY: plain OpenAL calls on a device/context this struct owns.
        unsafe {
            let device = (al.alc_open_device)(std::ptr::null());
            if device.is_null() {
                return Err("OpenAL Soft could not open the sound device".into());
            }
            let attrs = [ALC_HRTF_SOFT, 1, 0];
            let context = (al.alc_create_context)(device, attrs.as_ptr());
            if context.is_null() || (al.alc_make_context_current)(context) == 0 {
                (al.alc_close_device)(device);
                return Err("OpenAL Soft could not start".into());
            }
            // Hearken already works out distance (Mix::gain); OpenAL only places.
            (al.al_distance_model)(AL_NONE);
            let mut status: c_int = 0;
            (al.alc_get_integerv)(device, ALC_HRTF_STATUS_SOFT, 1, &mut status);
            // 1 enabled, 3 required, 4 headphones detected
            let hrtf = matches!(status, 1 | 3 | 4);
            log::info!("OpenAL Soft open; HRTF status {status} ({})", if hrtf { "on" } else { "off" });
            Ok(AlSide { al, device, context, hrtf, buffers: HashMap::new(), chans: HashMap::new(), next: 0 })
        }
    }

    /// A mono buffer for this clip, decoded once and kept. OpenAL places MONO sounds
    /// only (stereo would play un-placed), so every channel is folded to one.
    fn buffer(&mut self, key: &str, bytes: &[u8]) -> Result<(ALuint, f64), String> {
        if let Some(b) = self.buffers.get(key) {
            return Ok(*b);
        }
        let (samples, ch, rate) = decode(bytes)?;
        let mono: Vec<i16> = samples
            .chunks(ch)
            .map(|f| ((f.iter().sum::<f32>() / ch as f32).clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();
        let secs = mono.len() as f64 / rate.max(1) as f64;
        let spec_rate = rate;
        let mut buf: ALuint = 0;
        // SAFETY: the buffer is filled from a live slice of the stated size.
        unsafe {
            (self.al.al_gen_buffers)(1, &mut buf);
            (self.al.al_buffer_data)(
                buf,
                AL_FORMAT_MONO16,
                mono.as_ptr() as *const c_void,
                (mono.len() * 2) as ALsizei,
                spec_rate as ALsizei,
            );
        }
        self.buffers.insert(key.to_owned(), (buf, secs));
        Ok((buf, secs))
    }

    fn place(&self, src: ALuint, rel: Vec3) {
        // Hearken: x right, y ahead, z up. OpenAL's listener faces -Z with +Y up.
        // SAFETY: src is a live source this side owns.
        unsafe { (self.al.al_source3f)(src, AL_POSITION, rel.x, rel.z, -rel.y) };
    }

    fn play(&mut self, key: &str, bytes: &[u8], looping: bool, mix: Mix, from_s: f64) -> Result<Channel, String> {
        let rel = mix.relative.unwrap_or(Vec3::new(0.0, 1.0, 0.0)); // ahead until placed
        let (buf, len_s) = self.buffer(key, bytes)?;
        let mut src: ALuint = 0;
        // SAFETY: a new source on our context, bound to a buffer we own.
        unsafe {
            (self.al.al_gen_sources)(1, &mut src);
            (self.al.al_sourcei)(src, AL_BUFFER, buf as ALint);
            (self.al.al_sourcei)(src, AL_LOOPING, looping as ALint);
            (self.al.al_sourcei)(src, AL_SOURCE_SPATIALIZE_SOFT, 1);
            (self.al.al_sourcef)(src, AL_GAIN, mix.gain.max(0.0));
            (self.al.al_sourcef)(src, AL_PITCH, mix.pitch.clamp(0.05, 4.0));
        }
        self.place(src, rel);
        // SAFETY: as above.
        unsafe {
            (self.al.al_source_play)(src);
            if from_s > 0.0 && len_s > 0.0 {
                (self.al.al_sourcef)(src, AL_SEC_OFFSET, (from_s % len_s) as f32);
            }
        }
        self.next += 1;
        let ch = AL_CHANNEL | self.next;
        let g = mix.gain.max(0.0);
        self.chans.insert(ch, AlChan { src, gain: g, target: g, rate: 0.0, stopping: false, paused: false, len_s });
        Ok(ch)
    }

    fn set_mix(&mut self, ch: Channel, mix: Mix, ramp_ms: u32) {
        let Some(c) = self.chans.get_mut(&ch) else { return };
        if c.stopping {
            return;
        }
        let target = mix.gain.max(0.0);
        if ramp_ms == 0 {
            c.gain = target;
            c.rate = 0.0;
            // SAFETY: live source.
            unsafe { (self.al.al_sourcef)(c.src, AL_GAIN, target) };
        } else {
            c.rate = (target - c.gain).abs() / (ramp_ms as f32 / 1000.0);
        }
        c.target = target;
        let src = c.src;
        // SAFETY: live source.
        unsafe { (self.al.al_sourcef)(src, AL_PITCH, mix.pitch.clamp(0.05, 4.0)) };
        if let Some(rel) = mix.relative {
            self.place(src, rel);
        }
    }

    fn stop(&mut self, ch: Channel, fade_ms: u32) {
        let Some(c) = self.chans.get_mut(&ch) else { return };
        if fade_ms == 0 {
            // SAFETY: live source; reaped in update.
            unsafe { (self.al.al_source_stop)(c.src) };
        } else {
            c.rate = c.gain.max(1e-3) / (fade_ms as f32 / 1000.0);
            c.target = 0.0;
        }
        c.stopping = true;
    }

    fn release(&mut self, ch: Channel) {
        if let Some(c) = self.chans.get(&ch) {
            // A plain clip has no tail past its loop: let it play to its end.
            // SAFETY: live source.
            unsafe { (self.al.al_sourcei)(c.src, AL_LOOPING, 0) };
        }
    }

    fn pause(&mut self, ch: Channel, paused: bool) {
        let Some(c) = self.chans.get_mut(&ch) else { return };
        c.paused = paused;
        // SAFETY: live source.
        unsafe {
            if paused {
                (self.al.al_source_pause)(c.src)
            } else {
                (self.al.al_source_play)(c.src)
            }
        }
    }

    fn state(&self, src: ALuint) -> ALint {
        let mut st: ALint = 0;
        // SAFETY: live source.
        unsafe { (self.al.al_get_sourcei)(src, AL_SOURCE_STATE, &mut st) };
        st
    }

    fn is_playing(&self, ch: Channel) -> bool {
        self.chans.get(&ch).is_some_and(|c| matches!(self.state(c.src), AL_PLAYING | AL_PAUSED))
    }

    /// Run gain ramps and fades; free sources that ended or finished fading.
    fn update(&mut self, dt: f32) {
        let mut done = Vec::new();
        for (&ch, c) in self.chans.iter_mut() {
            if c.rate > 0.0 && c.gain != c.target {
                let step = c.rate * dt;
                c.gain = if c.gain < c.target { (c.gain + step).min(c.target) } else { (c.gain - step).max(c.target) };
                // SAFETY: live source.
                unsafe { (self.al.al_sourcef)(c.src, AL_GAIN, c.gain) };
            }
            let mut st: ALint = 0;
            // SAFETY: live source.
            unsafe { (self.al.al_get_sourcei)(c.src, AL_SOURCE_STATE, &mut st) };
            let faded = c.stopping && c.gain <= 0.0;
            if faded || !(st == AL_PLAYING || st == AL_PAUSED || c.paused) {
                done.push(ch);
            }
        }
        for ch in done {
            if let Some(c) = self.chans.remove(&ch) {
                // SAFETY: the source is ours and no longer referenced.
                unsafe {
                    (self.al.al_source_stop)(c.src);
                    (self.al.al_delete_sources)(1, &c.src);
                }
            }
        }
    }

    fn shutdown(&mut self) {
        // SAFETY: tearing down objects this side created, once.
        unsafe {
            for c in self.chans.values() {
                (self.al.al_source_stop)(c.src);
                (self.al.al_delete_sources)(1, &c.src);
            }
            for (buf, _) in self.buffers.values() {
                (self.al.al_delete_buffers)(1, buf);
            }
            self.chans.clear();
            self.buffers.clear();
            if !self.context.is_null() {
                (self.al.alc_make_context_current)(std::ptr::null_mut());
                (self.al.alc_destroy_context)(self.context);
                self.context = std::ptr::null_mut();
            }
            if !self.device.is_null() {
                (self.al.alc_close_device)(self.device);
                self.device = std::ptr::null_mut();
            }
        }
    }
}

/// Positioned sound files through OpenAL Soft (HRTF); everything else through Kira.
pub struct HrtfBackend {
    kira: KiraBackend,
    al: Option<AlSide>,
    last: Instant,
}

// SAFETY: the OpenAL device/context pointers are only touched through &mut self, from
// whichever single thread owns the backend (Hearken moves it once, then keeps it).
unsafe impl Send for HrtfBackend {}

impl HrtfBackend {
    pub fn open() -> Result<HrtfBackend, String> {
        let kira = KiraBackend::open()?;
        let al = match AlSide::open() {
            Ok(al) => Some(al),
            Err(e) => {
                log::warn!("No HRTF: {e}. Positioned sounds will be panned instead.");
                None
            }
        };
        HRTF_ACTIVE.store(al.as_ref().is_some_and(|a| a.hrtf), Ordering::Relaxed);
        Ok(HrtfBackend { kira, al, last: Instant::now() })
    }

    /// Whether positioned sounds are getting real HRTF right now.
    pub fn hrtf_on(&self) -> bool {
        self.al.as_ref().is_some_and(|a| a.hrtf)
    }

    fn try_al(&mut self, key: &str, source: &Source, looping: bool, mix: Mix, from_s: f64) -> Option<Channel> {
        if !HRTF_WANTED.load(Ordering::Relaxed) {
            return None;
        }
        if !is_world(key, &mix) {
            return None;
        }
        let al = self.al.as_mut()?;
        let Source::Clip(bytes) = source else { return None };
        match al.play(key, bytes, looping, mix, from_s) {
            Ok(ch) => Some(ch),
            Err(e) => {
                log::debug!("{key}: not through OpenAL ({e}); Kira plays it");
                None
            }
        }
    }
}

fn is_al(ch: Channel) -> bool {
    ch & AL_CHANNEL != 0
}

impl Backend for HrtfBackend {
    fn name(&self) -> String {
        format!("OpenAL Soft ({}) + {}", if self.hrtf_on() { "HRTF" } else { "no HRTF" }, self.kira.name())
    }

    fn play(&mut self, key: &str, source: Source, looping: bool, mix: Mix) -> Result<Channel, BackendError> {
        self.play_from(key, source, looping, mix, 0.0)
    }

    fn play_from(&mut self, key: &str, source: Source, looping: bool, mix: Mix, from_s: f64) -> Result<Channel, BackendError> {
        if let Some(ch) = self.try_al(key, &source, looping, mix, from_s) {
            return Ok(ch);
        }
        self.kira.play_from(key, source, looping, mix, from_s)
    }

    fn play_inserted(
        &mut self,
        key: &str,
        source: Source,
        looping: bool,
        mix: Mix,
        from_s: f64,
        insert: &hearken::audio::Insert,
    ) -> Result<Channel, BackendError> {
        if let Some(ch) = self.try_al(key, &source, looping, mix, from_s) {
            return Ok(ch);
        }
        self.kira.play_inserted(key, source, looping, mix, from_s, insert)
    }

    fn set_mix(&mut self, channel: Channel, mix: Mix, ramp_ms: u32) {
        match (&mut self.al, is_al(channel)) {
            (Some(al), true) => al.set_mix(channel, mix, ramp_ms),
            _ => self.kira.set_mix(channel, mix, ramp_ms),
        }
    }

    fn set_mix_ramped(&mut self, channel: Channel, mix: Mix, ramps: Ramps) {
        match (&mut self.al, is_al(channel)) {
            (Some(al), true) => al.set_mix(channel, mix, ramps.gain_ms),
            _ => self.kira.set_mix_ramped(channel, mix, ramps),
        }
    }

    fn length_s(&mut self, channel: Channel) -> Option<f64> {
        match (&self.al, is_al(channel)) {
            (Some(al), true) => al.chans.get(&channel).map(|c| c.len_s),
            _ => self.kira.length_s(channel),
        }
    }

    fn stop(&mut self, channel: Channel, fade_ms: u32) {
        match (&mut self.al, is_al(channel)) {
            (Some(al), true) => al.stop(channel, fade_ms),
            _ => self.kira.stop(channel, fade_ms),
        }
    }

    fn release(&mut self, channel: Channel, fade_ms: u32) {
        match (&mut self.al, is_al(channel)) {
            (Some(al), true) => al.release(channel),
            _ => self.kira.release(channel, fade_ms),
        }
    }

    fn set_loop_region(&mut self, channel: Channel, region: LoopRegion) {
        if !is_al(channel) {
            self.kira.set_loop_region(channel, region);
        }
    }

    fn pause(&mut self, channel: Channel, paused: bool) {
        match (&mut self.al, is_al(channel)) {
            (Some(al), true) => al.pause(channel, paused),
            _ => self.kira.pause(channel, paused),
        }
    }

    fn hold(&mut self, held: bool) {
        self.kira.hold(held);
    }

    fn is_playing(&mut self, channel: Channel) -> bool {
        match (&self.al, is_al(channel)) {
            (Some(al), true) => al.is_playing(channel),
            _ => self.kira.is_playing(channel),
        }
    }

    fn update(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        if let Some(al) = self.al.as_mut() {
            al.update(dt);
        }
        self.kira.update();
    }

    fn start_capture(&mut self, path: &std::path::Path) -> Result<(), BackendError> {
        self.kira.start_capture(path)
    }

    fn stop_capture(&mut self) -> Option<Result<std::path::PathBuf, BackendError>> {
        self.kira.stop_capture()
    }

    fn shutdown(&mut self) {
        if let Some(al) = self.al.as_mut() {
            al.shutdown();
        }
        self.kira.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sound file the game ships decodes for the 3D side.
    #[test]
    fn every_sound_file_decodes() {
        // A checkout without the sound files (they're not in the repo) has
        // nothing to check.
        if !std::path::Path::new("sounds/sfx").exists() {
            return;
        }
        let mut n = 0;
        for dir in ["sounds/sfx", "sounds/amb"] {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                let bytes = std::fs::read(&p).unwrap();
                let (samples, ch, rate) = decode(&bytes).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                assert!(!samples.is_empty() && ch >= 1 && rate > 0, "{}", p.display());
                n += 1;
            }
        }
        assert!(n > 20);
    }

    /// Needs a sound device and OpenAL Soft installed: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn openal_soft_opens_with_hrtf() {
        let mut b = HrtfBackend::open().expect("sound device");
        println!("backend: {}", b.name());
        assert!(b.hrtf_on(), "HRTF did not switch on");
        b.shutdown();
    }
}
