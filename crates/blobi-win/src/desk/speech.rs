//! Listening for dictation with the recogniser that is part of Windows. It works on this PC alone:
//! nothing that is said leaves it. (The Electron app asked for Chrome's speech service, which
//! Electron does not have.)
//!
//! `flow:heard` { text, final }, `flow:level` 0 to 1 and `flow:error` go to the window that asked.
use blobi_core::{json, SharedHost};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{Interface, Result, HRESULT, HSTRING, PWSTR};
use windows::Win32::Foundation::{LPARAM, WAIT_OBJECT_0};
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::WaitForSingleObject;

/// Speech's own "nothing by that name".
const SPERR_NOT_FOUND: HRESULT = HRESULT(0x8004503A_u32 as i32);

static NOW: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// Listens until `stop`, for one window at a time.
pub fn start(host: SharedHost, window: String) {
    stop();
    let on = Arc::new(AtomicBool::new(true));
    *NOW.lock() = Some(on.clone());
    let spawned = std::thread::Builder::new()
        .name("dictation".into())
        .spawn(move || {
            super::super::telemetry::win_com();
            if let Err(e) = listen(&host, &window, &on) {
                eprintln!("[flow] {e}");
                if on.load(Ordering::Acquire) {
                    let text = match e.code() {
                        SPERR_NOT_FOUND => "No microphone or speech recognition for this language",
                        _ => "The microphone could not be used",
                    };
                    host.emit_to(&window, "flow:error", vec![json!(text)]);
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("[flow] {e}");
    }
}

pub fn stop() {
    if let Some(on) = NOW.lock().take() {
        on.store(false, Ordering::Release);
    }
}

/// The user's own choice in Windows for one of speech's categories: a microphone, a recogniser.
unsafe fn chosen(category: windows::core::PCWSTR) -> Result<ISpObjectToken> {
    let all: ISpObjectTokenCategory =
        CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_INPROC_SERVER)?;
    all.SetId(category, false)?;
    let id = all.GetDefaultTokenId()?;
    let token: Result<ISpObjectToken> =
        CoCreateInstance(&SpObjectToken, None, CLSCTX_INPROC_SERVER);
    let token = token.and_then(|t| {
        t.SetId(
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR(id.0),
            false,
        )?;
        Ok(t)
    });
    CoTaskMemFree(Some(id.0 as *const _));
    token
}

/// Lets go of what an event brought along.
unsafe fn done(e: &SPEVENT) {
    // The kind of parameter is in the upper half of the first field.
    let kind = SPEVENTLPARAMTYPE((e._bitfield as u32 >> 16) as i32);
    if e.lParam.0 != 0 {
        if kind == SPET_LPARAM_IS_OBJECT || kind == SPET_LPARAM_IS_TOKEN {
            drop(windows::core::IUnknown::from_raw(e.lParam.0 as *mut _));
        } else if kind == SPET_LPARAM_IS_POINTER || kind == SPET_LPARAM_IS_STRING {
            CoTaskMemFree(Some(e.lParam.0 as *const _));
        }
    }
}

fn listen(host: &SharedHost, window: &str, on: &AtomicBool) -> Result<()> {
    // SAFETY: COM calls on objects made here, on one thread. Every event is let go of once, and a
    // result is only borrowed from the event that owns it.
    unsafe {
        let ears: ISpRecognizer =
            CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_INPROC_SERVER)?;
        ears.SetInput(&chosen(SPCAT_AUDIOIN)?, true)?;
        let context = ears.CreateRecoContext()?;
        context.SetNotifyWin32Event()?;
        let news = context.GetNotifyEventHandle();
        let bit = |e: SPEVENTENUM| 1u64 << e.0;
        let wanted = bit(SPEI_HYPOTHESIS)
            | bit(SPEI_RECOGNITION)
            | bit(SPEI_SR_AUDIO_LEVEL)
            | bit(SPEI_RESERVED1)
            | bit(SPEI_RESERVED2);
        context.SetInterest(wanted, wanted)?;
        let grammar = context.CreateGrammar(1)?;
        grammar.LoadDictation(windows::core::PCWSTR::null(), SPLO_STATIC)?;
        grammar.SetDictationState(SPRS_ACTIVE)?;

        while on.load(Ordering::Acquire) {
            if WaitForSingleObject(news, 100) != WAIT_OBJECT_0 {
                continue;
            }
            loop {
                let (mut e, mut n) = (SPEVENT::default(), 0);
                if context.GetEvents(1, &mut e, &mut n).is_err() || n == 0 {
                    break;
                }
                let kind = SPEVENTENUM(e._bitfield & 0xffff);
                if kind == SPEI_SR_AUDIO_LEVEL {
                    let level = (e.wParam.0 as f64 / 100.0).clamp(0.0, 1.0);
                    host.emit_to(window, "flow:level", vec![json!(level)]);
                } else if kind == SPEI_HYPOTHESIS || kind == SPEI_RECOGNITION {
                    if let Some(text) = words(e.lParam) {
                        let last = kind == SPEI_RECOGNITION;
                        host.emit_to(
                            window,
                            "flow:heard",
                            vec![json!({ "text": text, "final": last })],
                        );
                    }
                }
                done(&e);
            }
        }
        let _ = grammar.SetDictationState(SPRS_INACTIVE);
        let _ = ears.SetRecoState(SPRST_INACTIVE);
    }
    Ok(())
}

unsafe fn words(result: LPARAM) -> Option<String> {
    let raw = result.0 as *mut std::ffi::c_void;
    let result = ISpRecoResult::from_raw_borrowed(&raw)?;
    let mut text = PWSTR::null();
    let whole = SPPR_ALL_ELEMENTS.0 as u32;
    result.GetText(whole, whole, true, &mut text, None).ok()?;
    let s = HSTRING::from_wide(text.as_wide()).to_string();
    CoTaskMemFree(Some(text.0 as *const _));
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}
