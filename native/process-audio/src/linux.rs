//! Linux backend for the process-audio addon.
//!
//! Per-process WASAPI loopback does not exist on Linux. The honest behaviour
//! here is "unavailable": `is_supported()` returns false, enumeration returns
//! nothing, and `ProcessAudioCapture::new` errors out. Callers in the main
//! process already degrade to system-wide loopback (or silence) when the
//! addon reports unsupported, so nothing above this module changes.
//!
//! ponytail: a real Linux backend would target PipeWire (node-level capture
//! by application) or PulseAudio monitor sources. Add it here behind
//! `#[cfg(target_os = "linux")]` when feature parity is wanted; until then
//! Linux audio is system-wide loopback with the echo warning.

use crate::{AudioApp, CaptureFormat, LoopbackMode};

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: u32 = 2;

pub fn is_supported() -> bool {
    false
}

pub fn list_audio_apps() -> Result<Vec<AudioApp>, String> {
    Ok(Vec::new())
}

pub fn foreground_executable(_own_pid: u32) -> Option<String> {
    None
}

pub fn file_description(_path: &str) -> Option<String> {
    None
}

pub fn executable_for_pid(_pid: u32) -> Option<String> {
    None
}

pub fn parent_pid(_pid: u32) -> Option<u32> {
    None
}

pub fn pid_for_window(_hwnd: isize) -> Option<u32> {
    None
}

pub fn executable_name(_pid: u32) -> Option<String> {
    None
}

pub struct Capture;

impl Capture {
    pub fn open(_target_pid: u32, _mode: LoopbackMode) -> Result<Self, String> {
        Err("per-process loopback is Windows-only".to_owned())
    }
    pub fn start<F>(&mut self, _on_data: F) -> Result<(), String>
    where
        F: FnMut(&[u8]) + Send + 'static,
    {
        Err("per-process loopback is Windows-only".to_owned())
    }
    pub fn stop(&mut self) -> Result<(), String> {
        Ok(())
    }
}

// Keep the type alias consistent with win.rs for lib.rs.
pub type CaptureFormatAlias = CaptureFormat;