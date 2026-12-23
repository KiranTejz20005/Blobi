//! `ipc/volume.ts`: the default speakers' volume and mute through Core Audio
//! (`IAudioEndpointVolume`). Channels: `volume:get`, `volume:set`, `volume:mute`,
//! each answering `{level, muted}` (level rounded to 3 decimals) or `null`.
//!
//! Nothing is kept alive between calls: the default endpoint is looked up per call
//! (as the TS helper did) on a blocking-pool thread, and the COM objects are dropped
//! at once, so there is no helper to stop when idle.
use blobi_core::{json, Router, SharedHost, Store, Value};
use std::sync::Arc;

use windows::core::GUID;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// `f.ToString("0.###")` parsed back: three decimals.
pub fn round3(v: f32) -> f64 {
    ((v as f64) * 1000.0).round() / 1000.0
}

/// Clamp to 0..=1 and quantise as `toFixed(3)` did.
pub fn clamp_level(level: f64) -> f32 {
    (((level.clamp(0.0, 1.0)) * 1000.0).round() / 1000.0) as f32
}

#[derive(Clone, Copy)]
enum Cmd {
    Get,
    Set(f32),
    Mute(bool),
}

fn run(cmd: Cmd) -> Option<(f64, bool)> {
    super::win::com_mta();
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let vol: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let ctx = GUID::zeroed();
        match cmd {
            Cmd::Get => {}
            Cmd::Set(l) => vol.SetMasterVolumeLevelScalar(l, &ctx).ok()?,
            Cmd::Mute(m) => vol.SetMute(m, &ctx).ok()?,
        }
        let level = vol.GetMasterVolumeLevelScalar().ok()?;
        let muted = vol.GetMute().ok()?.as_bool();
        Some((round3(level), muted))
    }
}

async fn ask(cmd: Cmd) -> Value {
    let r = tokio::task::spawn_blocking(move || run(cmd))
        .await
        .ok()
        .flatten();
    match r {
        Some((level, muted)) => json!({ "level": level, "muted": muted }),
        None => Value::Null,
    }
}

pub fn register(r: &mut Router, _host: SharedHost, _store: Arc<Store>) {
    r.handle("volume:get", |_c, _a| async { Ok(ask(Cmd::Get).await) });
    r.handle("volume:set", |_c, a| async move {
        match a.first().and_then(|v| v.as_f64()) {
            Some(level) => Ok(ask(Cmd::Set(clamp_level(level))).await),
            None => Ok(Value::Null),
        }
    });
    r.handle("volume:mute", |_c, a| async move {
        let muted = match a.first() {
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
            Some(Value::String(s)) => !s.is_empty(),
            Some(Value::Array(_)) | Some(Value::Object(_)) => true,
            _ => false,
        };
        Ok(ask(Cmd::Mute(muted)).await)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_and_clamping() {
        assert_eq!(round3(0.3333333), 0.333);
        assert_eq!(round3(1.0), 1.0);
        assert_eq!(clamp_level(1.7), 1.0);
        assert_eq!(clamp_level(-3.0), 0.0);
        assert_eq!(clamp_level(0.12345), 0.123f32);
    }
}
