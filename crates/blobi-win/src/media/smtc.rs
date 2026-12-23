//! Port of `main/smtc.ts` + `smtc-worker.ts` on WinRT
//! `GlobalSystemMediaTransportControlsSessionManager`. Event driven: nothing runs
//! until SMTC signals a change. Channels: `smtc:get`, event `smtc:now-playing`.

use base64::Engine;
use blobi_core::{json, Router, SharedHost, Value};
use parking_lot::Mutex;

/// Album art is never shown larger than this; bigger art is shrunk to it once per track.
pub const ART: u32 = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    pub source_app_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub is_playing: bool,
    /// Seconds.
    pub position: f64,
    /// Seconds.
    pub duration: f64,
    pub thumbnail_url: Option<String>,
}

impl NowPlaying {
    pub fn to_json(&self) -> Value {
        json!({
            "sourceAppId": self.source_app_id,
            "title": self.title,
            "artist": self.artist,
            "album": self.album,
            "isPlaying": self.is_playing,
            "position": self.position,
            "duration": self.duration,
            "thumbnailUrl": self.thumbnail_url,
        })
    }
}

/// SMTC hands over raw image bytes with no media type: sniff PNG, else JPEG.
pub fn image_mime(bytes: &[u8]) -> &'static str {
    if bytes.len() > 8 && bytes[..4] == [0x89, 0x50, 0x4e, 0x47] {
        "image/png"
    } else {
        "image/jpeg"
    }
}

pub fn to_data_url(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    Some(format!(
        "data:{};base64,{}",
        image_mime(bytes),
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Target size for art whose shorter side exceeds [`ART`]: the shorter side becomes ART,
/// aspect preserved. `None` when it is already small enough.
pub fn art_target(width: u32, height: u32) -> Option<(u32, u32)> {
    if width.min(height) <= ART || width == 0 || height == 0 {
        return None;
    }
    let scale =
        |long: u32, short: u32| ((long as f64) * ART as f64 / short as f64).round().max(1.0) as u32;
    Some(if width > height {
        (scale(width, height), ART)
    } else {
        (ART, scale(height, width))
    })
}

/// 100ns ticks to seconds.
pub fn ticks_to_secs(ticks: i64) -> f64 {
    ticks as f64 / 10_000_000.0
}

static CURRENT: Mutex<Option<NowPlaying>> = Mutex::new(None);

#[cfg(windows)]
static STOP: Mutex<Option<tokio::sync::mpsc::UnboundedSender<imp::Msg>>> = Mutex::new(None);

pub fn register(r: &mut Router, host: SharedHost) {
    // The renderer asks once on mount; after that it listens.
    r.handle_sync("smtc:get", |_c, _a| {
        Ok(CURRENT
            .lock()
            .as_ref()
            .map(NowPlaying::to_json)
            .unwrap_or(Value::Null))
    });
    start_smtc(host);
}

#[cfg(windows)]
pub fn start_smtc(host: SharedHost) {
    imp::start(host);
}

#[cfg(not(windows))]
pub fn start_smtc(_host: SharedHost) {}

pub fn stop_smtc() {
    #[cfg(windows)]
    if let Some(tx) = STOP.lock().take() {
        let _ = tx.send(imp::Msg::Stop);
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::time::Duration;
    use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
    use windows::core::HSTRING;
    use windows::Foundation::TypedEventHandler;
    use windows::Graphics::Imaging::*;
    use windows::Media::Control::*;
    use windows::Storage::Streams::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    #[derive(Debug, Clone, Copy)]
    pub enum Msg {
        /// The current session changed: rebind its events, then refresh.
        Rebind,
        /// Track metadata (and maybe art) changed.
        Media,
        /// Playback state or timeline changed.
        State,
        Stop,
    }

    type Res<T> = windows::core::Result<T>;

    struct Bound {
        session: GlobalSystemMediaTransportControlsSession,
        tokens: [i64; 3],
    }
    impl Bound {
        fn unbind(self) {
            let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
            let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
            let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
        }
    }

    fn bind(
        manager: &GlobalSystemMediaTransportControlsSessionManager,
        tx: &UnboundedSender<Msg>,
    ) -> Res<Option<Bound>> {
        let session = match manager.GetCurrentSession() {
            Ok(s) => s,
            Err(_) => return Ok(None),
        };
        let t = tx.clone();
        let a = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = t.send(Msg::Media);
            Ok(())
        }))?;
        let t = tx.clone();
        let b = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = t.send(Msg::State);
            Ok(())
        }))?;
        let t = tx.clone();
        let c = session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = t.send(Msg::State);
            Ok(())
        }))?;
        Ok(Some(Bound {
            session,
            tokens: [a, b, c],
        }))
    }

    async fn read_bytes(stream: &IRandomAccessStreamWithContentType) -> Res<Vec<u8>> {
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.await?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf)?;
        Ok(buf)
    }

    /// Shrinks art whose shorter side exceeds [`ART`] to a JPEG (quality 0.88); `None` keeps the original.
    async fn shrink(stream: &IRandomAccessStreamWithContentType) -> Res<Option<Vec<u8>>> {
        stream.Seek(0)?;
        let decoder = BitmapDecoder::CreateAsync(stream)?.await?;
        let Some((w, h)) = art_target(decoder.PixelWidth()?, decoder.PixelHeight()?) else {
            return Ok(None);
        };
        let transform = BitmapTransform::new()?;
        transform.SetScaledWidth(w)?;
        transform.SetScaledHeight(h)?;
        transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
        let pixels = decoder
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Bgra8,
                BitmapAlphaMode::Ignore,
                &transform,
                ExifOrientationMode::IgnoreExifOrientation,
                ColorManagementMode::DoNotColorManage,
            )?
            .await?
            .DetachPixelData()?;
        let out = InMemoryRandomAccessStream::new()?;
        let props = BitmapPropertySet::new()?;
        let quality = BitmapTypedValue::Create(
            &windows::Foundation::PropertyValue::CreateSingle(0.88)?,
            windows::Foundation::PropertyType::Single,
        )?;
        props.Insert(&HSTRING::from("ImageQuality"), &quality)?;
        let encoder = BitmapEncoder::CreateWithEncodingOptionsAsync(
            BitmapEncoder::JpegEncoderId()?,
            &out,
            &props,
        )?
        .await?;
        encoder.SetPixelData(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
            w,
            h,
            96.0,
            96.0,
            &pixels,
        )?;
        encoder.FlushAsync()?.await?;
        let size = out.Size()? as u32;
        let reader = DataReader::CreateDataReader(&out.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.await?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf)?;
        Ok(Some(buf))
    }

    async fn thumbnail(
        props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
    ) -> Res<Option<String>> {
        let Ok(reference) = props.Thumbnail() else {
            return Ok(None);
        };
        let stream = reference.OpenReadAsync()?.await?;
        let bytes = read_bytes(&stream).await?;
        if bytes.is_empty() {
            return Ok(None);
        }
        Ok(to_data_url(&match shrink(&stream).await {
            Ok(Some(small)) => small,
            _ => bytes,
        }))
    }

    /// Thumbnail cache so timeline/playback events do not re-read the art.
    #[derive(Default)]
    struct Art {
        key: Option<(String, String, String, String)>,
        url: Option<String>,
    }

    async fn read(
        session: &GlobalSystemMediaTransportControlsSession,
        art: &mut Art,
        media_changed: bool,
    ) -> Res<NowPlaying> {
        let source_app_id = session.SourceAppUserModelId()?.to_string();
        let props = session.TryGetMediaPropertiesAsync()?.await?;
        let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
        let album = props
            .AlbumTitle()
            .map(|s| s.to_string())
            .unwrap_or_default();
        let key = (
            source_app_id.clone(),
            title.clone(),
            artist.clone(),
            album.clone(),
        );
        if media_changed || art.key.as_ref() != Some(&key) || art.url.is_none() {
            let url = thumbnail(&props).await.unwrap_or(None);
            *art = Art {
                key: Some(key),
                url,
            };
        }
        let is_playing = session
            .GetPlaybackInfo()
            .and_then(|p| p.PlaybackStatus())
            .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            .unwrap_or(false);
        let (position, duration) = session
            .GetTimelineProperties()
            .map(|t| {
                (
                    t.Position()
                        .map(|d| ticks_to_secs(d.Duration))
                        .unwrap_or(0.0),
                    t.EndTime()
                        .map(|d| ticks_to_secs(d.Duration))
                        .unwrap_or(0.0),
                )
            })
            .unwrap_or((0.0, 0.0));
        Ok(NowPlaying {
            source_app_id,
            title,
            artist,
            album,
            is_playing,
            position,
            duration,
            thumbnail_url: art.url.clone(),
        })
    }

    /// When the player last reported its timeline.
    fn reported_at(session: &GlobalSystemMediaTransportControlsSession) -> i64 {
        session
            .GetTimelineProperties()
            .and_then(|t| t.LastUpdatedTime())
            .map_or(0, |t| t.UniversalTime)
    }

    /// Runs `attempt` until it ends well, waiting longer after each failure; `Msg::Stop` ends the wait.
    pub(super) async fn keep_trying<E: std::fmt::Display>(
        rx: &mut UnboundedReceiver<Msg>,
        first_wait: Duration,
        mut attempt: impl AsyncFnMut(&mut UnboundedReceiver<Msg>) -> Result<(), E>,
    ) {
        let mut wait = first_wait;
        while let Err(e) = attempt(rx).await {
            eprintln!("[smtc] {e}; trying again in {wait:?}");
            let until = tokio::time::Instant::now() + wait;
            while let Ok(msg) = tokio::time::timeout_at(until, rx.recv()).await {
                if matches!(msg, Some(Msg::Stop) | None) {
                    return;
                }
            }
            wait = (wait * 2).min(first_wait * 16);
        }
    }

    /// Follows the current session until told to stop (`Ok`) or Windows refuses (`Err`).
    async fn run(
        host: &SharedHost,
        tx: &UnboundedSender<Msg>,
        rx: &mut UnboundedReceiver<Msg>,
    ) -> Res<()> {
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.await?;
        let t = tx.clone();
        let t1 = manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = t.send(Msg::Rebind);
            Ok(())
        }))?;
        let t = tx.clone();
        let t2 = manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = t.send(Msg::State);
            Ok(())
        }))?;
        let mut bound: Option<Bound> = None;
        let mut art = Art::default();
        let mut told: Option<(Option<NowPlaying>, i64)> = None;
        let mut next = Some(Msg::Rebind);

        loop {
            let msg = match next.take() {
                Some(m) => m,
                None => match rx.recv().await {
                    Some(m) => m,
                    None => break,
                },
            };
            let (mut rebind, mut media_changed, mut stop) = (false, false, false);
            let mut absorb = |m: Msg| match m {
                Msg::Rebind => {
                    rebind = true;
                    media_changed = true
                }
                Msg::Media => media_changed = true,
                Msg::State => {}
                Msg::Stop => stop = true,
            };
            absorb(msg);
            // Coalesce a burst of events into one refresh.
            tokio::time::sleep(Duration::from_millis(40)).await;
            while let Ok(m) = rx.try_recv() {
                absorb(m);
            }
            if stop {
                break;
            }
            if rebind {
                if let Some(b) = bound.take() {
                    b.unbind();
                }
                bound = bind(&manager, tx).unwrap_or(None);
            }
            let now = match &bound {
                None => None,
                Some(b) => match read(&b.session, &mut art, media_changed).await {
                    Ok(n) => Some(n),
                    Err(e) => {
                        eprintln!("[smtc] refresh failed: {e}");
                        continue;
                    }
                },
            };
            if bound.is_none() {
                art = Art::default();
            }
            // Players often announce the same state several times over; each one would carry the
            // art again. The same position reported anew (a loop) has a new time and is sent.
            let at = bound.as_ref().map_or(0, |b| reported_at(&b.session));
            let news = (now, at);
            if told.as_ref() == Some(&news) {
                continue;
            }
            let payload = news
                .0
                .as_ref()
                .map(NowPlaying::to_json)
                .unwrap_or(Value::Null);
            *CURRENT.lock() = news.0.clone();
            told = Some(news);
            host.emit_all("smtc:now-playing", vec![payload]);
        }
        let _ = manager.RemoveCurrentSessionChanged(t1);
        let _ = manager.RemoveSessionsChanged(t2);
        if let Some(b) = bound.take() {
            b.unbind();
        }
        Ok(())
    }

    pub fn start(host: SharedHost) {
        let (tx, mut rx) = unbounded_channel();
        {
            let mut slot = STOP.lock();
            if slot.is_some() {
                return;
            }
            *slot = Some(tx.clone());
        }
        let spawned = std::thread::Builder::new()
            .name("smtc".into())
            .spawn(move || {
                // SAFETY: called once on this new thread, which uses no COM object after it ends.
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_time()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => return eprintln!("[smtc] runtime: {e}"),
                };
                // Early after sign-in the media service may not answer yet.
                rt.block_on(keep_trying(&mut rx, Duration::from_secs(2), async |rx| {
                    run(&host, &tx, rx).await
                }));
                STOP.lock().take();
            });
        if let Err(e) = spawned {
            eprintln!("[smtc] cannot start worker: {e}");
            STOP.lock().take();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_mime_and_encodes() {
        let png = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00];
        assert_eq!(image_mime(&png), "image/png");
        assert_eq!(
            image_mime(&[0xff, 0xd8, 0xff, 0xe0, 0, 0, 0, 0, 0]),
            "image/jpeg"
        );
        assert_eq!(image_mime(&[0x89, 0x50, 0x4e, 0x47]), "image/jpeg"); // too short, like the TS (>8)
        assert_eq!(to_data_url(&[]), None);
        assert_eq!(
            to_data_url(&[0xff, 0xd8]).unwrap(),
            "data:image/jpeg;base64,/9g="
        );
    }

    #[test]
    fn art_sizing() {
        assert_eq!(art_target(256, 256), None);
        assert_eq!(art_target(300, 200), None);
        assert_eq!(art_target(512, 512), Some((256, 256)));
        assert_eq!(art_target(4000, 2000), Some((512, 256)));
        assert_eq!(art_target(1000, 3000), Some((256, 768)));
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_start_is_tried_again_until_stopped() {
        use std::time::Duration;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut tries = 0;
        rt.block_on(imp::keep_trying(
            &mut rx,
            Duration::from_millis(1),
            async |_| {
                tries += 1;
                if tries < 3 {
                    Err("not yet")
                } else {
                    Ok(())
                }
            },
        ));
        assert_eq!(tries, 3);
        // stopped while waiting: no further attempt, no wait to the end
        tx.send(imp::Msg::State).unwrap();
        tx.send(imp::Msg::Stop).unwrap();
        let mut tries = 0;
        rt.block_on(imp::keep_trying(
            &mut rx,
            Duration::from_secs(600),
            async |_| {
                tries += 1;
                Err("never")
            },
        ));
        assert_eq!(tries, 1);
    }

    #[test]
    fn json_shape_matches_renderer() {
        let n = NowPlaying {
            source_app_id: "Spotify.exe".into(),
            title: "t".into(),
            artist: "a".into(),
            album: "b".into(),
            is_playing: true,
            position: ticks_to_secs(15_000_000),
            duration: 200.0,
            thumbnail_url: None,
        };
        let v = n.to_json();
        assert_eq!(v["sourceAppId"], "Spotify.exe");
        assert_eq!(v["isPlaying"], true);
        assert_eq!(v["position"], 1.5);
        assert!(v["thumbnailUrl"].is_null());
        assert_eq!(v.as_object().unwrap().len(), 8);
    }

    /// Live smoke test against the real SMTC (run with `--ignored --nocapture`).
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn live_smoke() {
        struct H;
        impl blobi_core::Host for H {
            fn emit_all(&self, c: &str, a: Vec<Value>) {
                let s = a[0].to_string();
                println!("{c}: {}", &s[..s.len().min(300)]);
            }
            fn emit_to(&self, _: &str, _: &str, _: Vec<Value>) {}
            fn emit_except(&self, _: &str, _: &str, _: Vec<Value>) {}
            fn windows(&self) -> Vec<String> {
                vec![]
            }
        }
        start_smtc(std::sync::Arc::new(H));
        std::thread::sleep(std::time::Duration::from_secs(3));
        println!(
            "current: {:?}",
            CURRENT
                .lock()
                .as_ref()
                .map(|n| (n.title.clone(), n.thumbnail_url.as_ref().map(|u| u.len())))
        );
        stop_smtc();
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}
