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
//!
//! OpenAL is only kept when it's earning its place (1.0.1, after a player's Windows PC
//! crashed in it with a 7.1, 96 kHz sound card):
//! - On Windows only our own soft_oal.dll, beside the game, is loaded: never an
//!   OpenAL32.dll that some other installer left in Windows.
//! - If HRTF doesn't switch on (surround, odd sample rates), OpenAL is closed again
//!   at once and everything pans through Kira, which sounds the same without HRTF.
//! - A note (`STARTING`) is written to the data folder before OpenAL loads and
//!   removed once it has played positioned sounds for a while, or the game closes
//!   normally. If the note is still there at the next start, OpenAL crashed the game,
//!   so it isn't loaded again: 3D sound goes off (`OFF`), the title says so, and
//!   Settings can turn it back on.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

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
const AL_VERSION: ALenum = 0xB002;
const AL_RENDERER: ALenum = 0xB003;
const ALC_DEVICE_SPECIFIER: c_int = 0x1005;
const ALC_HRTF_SOFT: c_int = 0x1992;
const ALC_HRTF_STATUS_SOFT: c_int = 0x1993;

/// Positioned sounds really are going through HRTF: set once the backend opens.
pub static HRTF_ACTIVE: AtomicBool = AtomicBool::new(false);

/// The last HRTF status OpenAL reported (-1 before it's asked): 1, 3 and 4 are on;
/// 5 is "unsupported format", what a surround or 96 kHz device gives.
pub static HRTF_STATUS: AtomicI32 = AtomicI32::new(-1);

/// This start found the game had crashed while starting OpenAL last time, and
/// turned 3D sound off. The title says so once and clears it.
pub static TURNED_OFF_AFTER_CRASH: AtomicBool = AtomicBool::new(false);

/// Whether 3D sound was wanted when this copy started, so Settings can tell the
/// player a change waits for the next start.
static WANTED_AT_START: AtomicBool = AtomicBool::new(true);

/// Written before OpenAL loads; removed once it has proved itself.
const STARTING: &str = "3d-sound-starting.txt";
/// There when 3D sound is off: "crash" if the game turned it off, "player" if Settings did.
const OFF: &str = "3d-sound-off.txt";
/// How long positioned sounds play through OpenAL before it counts as safe.
const SETTLE: Duration = Duration::from_secs(10);

/// The game's data folder, where the two notes live. The settings file can be
/// sealed, and the backend opens before settings load, so these are plain files.
fn notes_dir() -> PathBuf {
    let g = <crate::ChristmasGame as hearken::Game>::DATA_DIR;
    let prefix = <crate::ChristmasGame as hearken::Game>::ENV_PREFIX;
    hearken::paths::Paths::discover(g, prefix).data_dir
}

/// Whether the player wants 3D sound (the Settings row): on unless switched off.
pub fn three_d_wanted() -> bool {
    !notes_dir().join(OFF).exists()
}

/// Whether the Settings row differs from what this copy started with.
pub fn three_d_changed() -> bool {
    three_d_wanted() != WANTED_AT_START.load(Ordering::Relaxed)
}

/// Switch 3D sound on or off for the next start.
pub fn set_three_d(on: bool) {
    set_three_d_in(&notes_dir(), on);
}

fn set_three_d_in(dir: &Path, on: bool) {
    let off = dir.join(OFF);
    let r = if on {
        let _ = std::fs::remove_file(dir.join(STARTING));
        std::fs::remove_file(&off).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
    } else {
        std::fs::write(&off, "player\n")
    };
    match r {
        Ok(()) => log::info!("3D sound switched {} for the next start", if on { "on" } else { "off" }),
        Err(e) => log::warn!("could not save the 3D sound setting in {}: {e}", off.display()),
    }
}

/// OpenAL for this start, or None to pan everything through Kira. See the top of
/// this file for the rules. `dir` holds the notes.
fn open_3d(dir: &Path) -> Option<AlSide> {
    let off = dir.join(OFF);
    let starting = dir.join(STARTING);
    if off.exists() {
        WANTED_AT_START.store(false, Ordering::Relaxed);
        let why = std::fs::read_to_string(&off).unwrap_or_default();
        log::info!("3D sound is off ({}); not loading OpenAL", why.trim());
        return None;
    }
    if starting.exists() {
        log::warn!(
            "The game closed while OpenAL was running last time ({} was left behind). \
             3D sound is off until Settings turns it back on.",
            starting.display()
        );
        let _ = std::fs::write(&off, "crash\n");
        let _ = std::fs::remove_file(&starting);
        WANTED_AT_START.store(false, Ordering::Relaxed);
        TURNED_OFF_AFTER_CRASH.store(true, Ordering::Relaxed);
        return None;
    }
    if let Err(e) = std::fs::write(&starting, "OpenAL is starting\n") {
        log::warn!("could not write {}: {e}; a crash in OpenAL won't be caught", starting.display());
    }
    // A test stands in for a crash inside OpenAL here (tests below).
    if std::env::var_os("SANTA_TEST_CRASH_3D").is_some() {
        log::error!("SANTA_TEST_CRASH_3D: dying as OpenAL starts");
        std::process::abort();
    }
    match AlSide::open() {
        Ok(al) if al.hrtf => Some(al), // the note stays until OpenAL settles
        Ok(mut al) => {
            log::info!("HRTF didn't switch on, so OpenAL is closed again; positioned sounds will be panned");
            al.shutdown();
            let _ = std::fs::remove_file(&starting);
            None
        }
        Err(e) => {
            log::warn!("No HRTF: {e}. Positioned sounds will be panned instead.");
            let _ = std::fs::remove_file(&starting);
            None
        }
    }
}

/// OpenAL channels live in their own id space so they never collide with Kira's.
const AL_CHANNEL: Channel = 1 << 62;

/// Where OpenAL Soft might be: beside the game (a release ships it there), then on
/// a Mac or Linux the usual system names. On Windows only our own soft_oal.dll:
/// an OpenAL32.dll in Windows could be any version, or Creative's own router.
/// Never Apple's own OpenAL framework, which has no HRTF.
fn library_candidates() -> Vec<std::path::PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["soft_oal.dll"]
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
    if !cfg!(windows) {
        out.extend(names.iter().map(|n| n.into()));
    }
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
    alc_get_string: unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char,
    al_get_string: unsafe extern "C" fn(ALenum) -> *const c_char,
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
            log::info!("OpenAL: loaded {}", path.display());
            return Ok(Al {
                alc_open_device: sym!("alcOpenDevice"),
                alc_create_context: sym!("alcCreateContext"),
                alc_make_context_current: sym!("alcMakeContextCurrent"),
                alc_destroy_context: sym!("alcDestroyContext"),
                alc_close_device: sym!("alcCloseDevice"),
                alc_get_integerv: sym!("alcGetIntegerv"),
                alc_get_string: sym!("alcGetString"),
                al_get_string: sym!("alGetString"),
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
        // Each step is logged first, so if OpenAL takes the game down the session
        // log says where.
        // SAFETY: plain OpenAL calls on a device/context this struct owns.
        unsafe {
            log::info!("OpenAL: opening the sound device");
            let device = (al.alc_open_device)(std::ptr::null());
            if device.is_null() {
                return Err("OpenAL Soft could not open the sound device".into());
            }
            log::info!("OpenAL: device {}; creating the context", text((al.alc_get_string)(device, ALC_DEVICE_SPECIFIER)));
            let attrs = [ALC_HRTF_SOFT, 1, 0];
            let context = (al.alc_create_context)(device, attrs.as_ptr());
            if context.is_null() || (al.alc_make_context_current)(context) == 0 {
                (al.alc_close_device)(device);
                return Err("OpenAL Soft could not start".into());
            }
            log::info!(
                "OpenAL: context made ({}, {})",
                text((al.al_get_string)(AL_RENDERER)),
                text((al.al_get_string)(AL_VERSION))
            );
            // Hearken already works out distance (Mix::gain); OpenAL only places.
            (al.al_distance_model)(AL_NONE);
            let mut status: c_int = 0;
            (al.alc_get_integerv)(device, ALC_HRTF_STATUS_SOFT, 1, &mut status);
            HRTF_STATUS.store(status, Ordering::Relaxed);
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
        let mut buf: ALuint = 0;
        // SAFETY: the buffer is filled from a live slice of the stated size.
        unsafe {
            (self.al.al_gen_buffers)(1, &mut buf);
            (self.al.al_buffer_data)(
                buf,
                AL_FORMAT_MONO16,
                mono.as_ptr() as *const c_void,
                (mono.len() * 2) as ALsizei,
                rate as ALsizei,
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
        log::info!("OpenAL: closing");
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

/// An OpenAL string for the log.
fn text(p: *const c_char) -> String {
    if p.is_null() {
        return "?".into();
    }
    // SAFETY: OpenAL hands back a NUL-terminated string it keeps alive.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Positioned sound files through OpenAL Soft (HRTF); everything else through Kira.
pub struct HrtfBackend {
    kira: KiraBackend,
    al: Option<AlSide>,
    last: Instant,
    /// Where the STARTING note is.
    notes: PathBuf,
    /// When the first positioned sound went through OpenAL.
    first_al: Option<Instant>,
    /// OpenAL has played long enough that the STARTING note is gone.
    settled: bool,
}

// SAFETY: the OpenAL device/context pointers are only touched through &mut self, from
// whichever single thread owns the backend (Hearken moves it once, then keeps it).
unsafe impl Send for HrtfBackend {}

impl HrtfBackend {
    pub fn open() -> Result<HrtfBackend, String> {
        let kira = KiraBackend::open()?;
        let notes = notes_dir();
        let al = open_3d(&notes);
        HRTF_ACTIVE.store(al.as_ref().is_some_and(|a| a.hrtf), Ordering::Relaxed);
        let settled = al.is_none();
        Ok(HrtfBackend { kira, al, last: Instant::now(), notes, first_al: None, settled })
    }

    /// OpenAL has survived: the next start needn't be wary of it.
    fn settle(&mut self) {
        if !self.settled {
            self.settled = true;
            let _ = std::fs::remove_file(self.notes.join(STARTING));
        }
    }

    /// Whether positioned sounds are getting real HRTF right now.
    pub fn hrtf_on(&self) -> bool {
        self.al.as_ref().is_some_and(|a| a.hrtf)
    }

    fn try_al(&mut self, key: &str, source: &Source, looping: bool, mix: Mix, from_s: f64) -> Option<Channel> {
        // Only positioned sounds go through HRTF.
        mix.relative?;
        let al = self.al.as_mut()?;
        let Source::Clip(bytes) = source else { return None };
        match al.play(key, bytes, looping, mix, from_s) {
            Ok(ch) => {
                self.first_al.get_or_insert_with(Instant::now);
                Some(ch)
            }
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
        if !self.settled && self.first_al.is_some_and(|t| t.elapsed() >= SETTLE) {
            log::info!("OpenAL has played positioned sounds for {}s; it's staying on", SETTLE.as_secs());
            self.settle();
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
        self.al = None;
        self.settle();
        self.kira.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sound file the game ships decodes for the 3D side.
    #[test]
    fn every_sound_file_decodes() {
        // A checkout that hasn't opened sounds.enc (tools/seal_sounds.sh)
        // has nothing to check.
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

    /// A fresh, empty notes folder for one test.
    fn notes(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("santa-3d-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Runs one of the `child_*` tests below in a new copy of this test program,
    /// with `env` set: OpenAL reads its config once per process, and a crash
    /// has to happen somewhere other than here.
    fn child(name: &str, env: &[(&str, &std::ffi::OsStr)]) -> std::process::Output {
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", &format!("hrtf::tests::{name}"), "--ignored", "--nocapture", "--test-threads=1"]);
        cmd.env("SANTA_3D_CHILD", "1");
        for (k, v) in env {
            cmd.env(k, v);
        }
        let out = cmd.output().unwrap();
        println!("--- {name}:\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        out
    }

    fn in_child() -> Option<PathBuf> {
        std::env::var_os("SANTA_3D_CHILD")?;
        std::env::var_os("SANTA_3D_NOTES").map(PathBuf::from)
    }

    #[test]
    #[ignore]
    fn child_open_3d() {
        let Some(dir) = in_child() else { return };
        if let Some(mut al) = open_3d(&dir) {
            // A positioned sound for a moment, the way the game plays one.
            let tone: Vec<u8> = {
                let mut w = Vec::new();
                let spec = hound::WavSpec { channels: 1, sample_rate: 44100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
                let mut wr = hound::WavWriter::new(std::io::Cursor::new(&mut w), spec).unwrap();
                for i in 0..44100 {
                    wr.write_sample(((i as f32 * 0.06).sin() * 8000.0) as i16).unwrap();
                }
                wr.finalize().unwrap();
                w
            };
            let mix = Mix { relative: Some(Vec3::new(3.0, -2.0, 0.0)), ..Mix::UNITY };
            let ch = al.play("test/tone", &tone, false, mix, 0.0).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            al.update(0.3);
            assert!(al.is_playing(ch), "the positioned sound isn't playing");
            al.shutdown();
            // HrtfBackend clears the note once OpenAL settles or the game closes.
            let kept = dir.join(STARTING).exists();
            let _ = std::fs::remove_file(dir.join(STARTING));
            println!("\nRESULT hrtf=on status={} note={}", HRTF_STATUS.load(Ordering::Relaxed), if kept { "kept" } else { "gone" });
        } else {
            let kept = dir.join(STARTING).exists();
            println!("\nRESULT hrtf=off status={} note={}", HRTF_STATUS.load(Ordering::Relaxed), if kept { "kept" } else { "gone" });
        }
    }

    #[test]
    #[ignore]
    fn child_crash() {
        let Some(dir) = in_child() else { return };
        open_3d(&dir);
        unreachable!("SANTA_TEST_CRASH_3D should have stopped the program");
    }

    /// A start that dies while OpenAL is starting leaves its note behind; the next
    /// start sees it, turns 3D sound off and says so; Settings turns it back on.
    #[test]
    fn a_crash_in_openal_turns_3d_off_next_time() {
        let dir = notes("crash");
        let out = child("child_crash", &[("SANTA_3D_NOTES", dir.as_os_str()), ("SANTA_TEST_CRASH_3D", "1".as_ref())]);
        assert!(!out.status.success(), "the crashing start didn't crash");
        assert!(dir.join(STARTING).exists(), "the crash left no note");

        assert!(open_3d(&dir).is_none(), "OpenAL was loaded again after a crash");
        assert!(TURNED_OFF_AFTER_CRASH.load(Ordering::Relaxed));
        assert!(dir.join(OFF).exists() && !dir.join(STARTING).exists());
        assert!(open_3d(&dir).is_none(), "3D sound came back on by itself");

        set_three_d_in(&dir, true);
        assert!(!dir.join(OFF).exists() && !dir.join(STARTING).exists());
        set_three_d_in(&dir, false);
        assert_eq!(std::fs::read_to_string(dir.join(OFF)).unwrap().trim(), "player");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Windows loads only our own soft_oal.dll, from beside the game.
    #[test]
    fn windows_never_loads_a_system_openal() {
        for p in library_candidates() {
            let name = p.file_name().unwrap().to_string_lossy().to_ascii_lowercase();
            if cfg!(windows) {
                assert_eq!(name, "soft_oal.dll", "{}", p.display());
                assert!(p.is_absolute(), "{} would be searched for", p.display());
            }
            assert!(!name.contains("openal32"), "{}", p.display());
        }
    }

    /// OpenAL Soft writing to a file instead of a sound card, set up as `channels`
    /// at `rate`. Prints the child's RESULT line.
    fn fake_device(name: &str, channels: &str, rate: u32) -> String {
        let lib = std::env::var_os("SANTA_OPENAL").expect("SANTA_OPENAL: the OpenAL Soft library to test");
        let dir = notes(name);
        let conf = dir.join("alsoft.ini");
        let wav = dir.join("out.wav");
        std::fs::write(
            &conf,
            format!(
                "[general]\ndrivers = wave\nchannels = {channels}\nfrequency = {rate}\nstereo-mode = headphones\n[wave]\nfile = {}\n",
                wav.display().to_string().replace('\\', "/")
            ),
        )
        .unwrap();
        let out = child(
            "child_open_3d",
            &[("SANTA_3D_NOTES", dir.as_os_str()), ("SANTA_OPENAL", &lib), ("ALSOFT_CONF", conf.as_os_str())],
        );
        assert!(out.status.success(), "{name}: the start crashed");
        assert!(!dir.join(OFF).exists(), "{name}: 3D sound got switched off");
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let line = stdout.lines().find_map(|l| l.find("RESULT").map(|i| l[i..].to_string())).expect("no RESULT");
        let _ = std::fs::remove_dir_all(&dir);
        line
    }

    /// The setup that crashed a player's PC: 7.1 surround at 96 kHz. HRTF can't
    /// switch on (status 5), so OpenAL closes again and everything pans.
    /// Needs OpenAL Soft: `SANTA_OPENAL=<path> cargo test --lib fake_openal_ -- --ignored`.
    #[test]
    #[ignore]
    fn fake_openal_surround_96k_closes_openal() {
        assert_eq!(fake_device("surround", "surround71", 96000), "RESULT hrtf=off status=5 note=gone");
    }

    /// Ordinary stereo headphones still get real 3D.
    #[test]
    #[ignore]
    fn fake_openal_stereo_headphones_keep_hrtf() {
        // The note stays while OpenAL is running and unproven.
        assert_eq!(fake_device("stereo", "stereo", 48000), "RESULT hrtf=on status=1 note=kept");
    }

    /// An OpenAL32.dll where Windows would find it, and no soft_oal.dll of ours:
    /// the game doesn't touch it.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn fake_openal_stray_openal32_is_ignored() {
        let lib = std::env::var_os("SANTA_OPENAL").expect("SANTA_OPENAL");
        let exe_dir = std::env::current_exe().unwrap().parent().unwrap().to_owned();
        assert!(!exe_dir.join("soft_oal.dll").exists());
        let cwd = std::env::current_dir().unwrap();
        let strays = [exe_dir.join("OpenAL32.dll"), cwd.join("OpenAL32.dll")];
        for s in &strays {
            std::fs::copy(&lib, s).unwrap();
        }
        std::env::remove_var("SANTA_OPENAL");
        let r = Al::load();
        for s in &strays {
            let _ = std::fs::remove_file(s);
        }
        std::env::set_var("SANTA_OPENAL", &lib);
        assert!(r.is_err(), "a stray OpenAL32.dll was loaded");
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
