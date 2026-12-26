//! Hearing a phrase, by Windows' own recognizer (SAPI). It works on this computer alone, and
//! only for the phrases it's given.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ophanim_core::speech::Phrase;
use windows::Win32::Foundation::LPARAM;
use windows::Win32::Media::Speech::{
    ISpGrammarBuilder, ISpObjectToken, ISpObjectTokenCategory, ISpRecoContext, ISpRecoResult,
    ISpRecognizer, SPCAT_RECOGNIZERS, SPEI_RECOGNITION, SPEI_RESERVED1, SPEI_RESERVED2,
    SPET_LPARAM_IS_OBJECT, SPEVENT, SPRAF_Active, SPRAF_TopLevel, SPRECOGNIZERSTATUS, SPRS_ACTIVE,
    SPRST_ACTIVE, SPRST_INACTIVE_WITH_PURGE, SPSTATEHANDLE, SPWT_LEXICAL, SpInprocRecognizer,
    SpMMAudioIn, SpObjectTokenCategory,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::core::{HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Result, w};

/// How long it waits for a phrase.
const PATIENCE: Duration = Duration::from_secs(8);
/// How often it looks whether it should stop, milliseconds.
const LOOK_EVERY: u32 = 100;
/// The one rule of the grammar.
const RULE: u32 = 1;
/// All of a phrase's words: SAPI's `SP_GETWHOLEPHRASE`.
const WHOLE: u32 = u32::MAX;

/// Why it can't listen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failed {
    /// There's none, or Windows' privacy settings keep it.
    NoMicrophone,
    /// Windows has no recognizer for English.
    NoEnglish,
    /// With Windows' number for it.
    Other(i32),
}

/// COM on this thread, for as long as it's needed.
struct Com;

impl Com {
    fn start() -> Result<Self> {
        // SAFETY: every success is matched by the one `CoUninitialize` in `drop`.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: `start` succeeded on this thread: `Com` never leaves `listen`.
        unsafe { CoUninitialize() };
    }
}

/// Listens until one of `phrases` is said, and gives it; `None` if none was, or `stop` is
/// set. To be called on a thread of its own.
///
/// # Errors
/// If there's nothing to listen with.
pub fn listen(
    phrases: &[Phrase],
    stop: &AtomicBool,
) -> std::result::Result<Option<String>, Failed> {
    let other = |e: windows::core::Error| Failed::Other(e.code().0);
    // Dropped after everything below, as it was made before it.
    let _com = Com::start().map_err(other)?;
    let recognizer = english().map_err(other)?.ok_or(Failed::NoEnglish)?;
    let no_microphone = |_| Failed::NoMicrophone;
    // SAFETY: COM is started on this thread; the class is SAPI's default microphone.
    let microphone: IUnknown =
        unsafe { CoCreateInstance(&SpMMAudioIn, None, CLSCTX_ALL) }.map_err(no_microphone)?;
    // SAFETY: both are live; the recognizer keeps its own count of the microphone.
    unsafe { recognizer.SetInput(&microphone, true) }.map_err(no_microphone)?;
    // SAFETY: the recognizer is live.
    let context = unsafe { recognizer.CreateRecoContext() }.map_err(other)?;
    // SAFETY: the context is live; the interest is a mask of events with SAPI's check bits.
    unsafe {
        context.SetNotifyWin32Event().map_err(other)?;
        let interest =
            (1u64 << SPEI_RECOGNITION.0) | (1u64 << SPEI_RESERVED1.0) | (1u64 << SPEI_RESERVED2.0);
        context.SetInterest(interest, interest).map_err(other)?
    };
    let mut status = SPRECOGNIZERSTATUS::default();
    // SAFETY: writes into `status`, which outlives the call.
    unsafe { recognizer.GetStatus(&raw mut status) }.map_err(other)?;
    // SAFETY: the context is live.
    let grammar = unsafe { context.CreateGrammar(0) }.map_err(other)?;
    build(&grammar, status.aLangID[0], phrases).map_err(other)?;
    // SAFETY: the grammar is live, and `build` made the rule.
    unsafe { grammar.SetRuleIdState(RULE, SPRS_ACTIVE) }.map_err(other)?;
    // SAFETY: the recognizer is live. The microphone is opened here.
    unsafe { recognizer.SetRecoState(SPRST_ACTIVE) }.map_err(no_microphone)?;
    let heard = wait(&context, stop).map_err(other);
    // Lets go of the microphone at once.
    // SAFETY: the recognizer is live.
    let _ = unsafe { recognizer.SetRecoState(SPRST_INACTIVE_WITH_PURGE) };
    heard
}

/// A recognizer of this process alone, for any kind of English.
fn english() -> Result<Option<ISpRecognizer>> {
    // SAFETY: COM is started on this thread, and the class has this interface.
    let engines: ISpObjectTokenCategory =
        unsafe { CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL) }?;
    // SAFETY: the texts are constants that end in zero.
    unsafe { engines.SetId(SPCAT_RECOGNIZERS, false) }?;
    // 9 is English of any country.
    // SAFETY: as above.
    let Ok(found) = (unsafe { engines.EnumTokens(w!("Language=9"), PCWSTR::null()) }) else {
        return Ok(None);
    };
    let mut engine: Option<ISpObjectToken> = None;
    // SAFETY: room for the one token that's asked for.
    unsafe { found.Next(1, &raw mut engine, None) }?;
    let Some(engine) = engine else {
        return Ok(None);
    };
    // SAFETY: COM is started on this thread, and the class has this interface.
    let recognizer: ISpRecognizer =
        unsafe { CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL) }?;
    // SAFETY: both are live.
    unsafe { recognizer.SetRecognizer(&engine) }?;
    Ok(Some(recognizer))
}

/// Makes the grammar's rule: any one of the phrases.
fn build(grammar: &ISpGrammarBuilder, language: u16, phrases: &[Phrase]) -> Result<()> {
    let mut start = SPSTATEHANDLE::default();
    let attributes = (SPRAF_TopLevel.0 | SPRAF_Active.0) as u32;
    // SAFETY: the grammar is live, and `start` outlives the call.
    unsafe {
        grammar.ResetGrammar(language)?;
        grammar.GetRule(PCWSTR::null(), RULE, attributes, true, &raw mut start)?
    };
    for phrase in phrases {
        let mut from = start;
        for (i, slot) in phrase.iter().enumerate() {
            // No state is the rule's end.
            let mut to = SPSTATEHANDLE::default();
            if i + 1 < phrase.len() {
                // SAFETY: `start` is a state of this grammar, and `to` outlives the call.
                unsafe { grammar.CreateNewState(start, &raw mut to) }?;
            }
            for word in &slot.words {
                step(grammar, from, to, Some(word))?;
            }
            if slot.is_optional {
                step(grammar, from, to, None)?;
            }
            from = to;
        }
    }
    // SAFETY: the grammar is live.
    unsafe { grammar.Commit(0) }
}

/// From one state to the next by saying `words`, or nothing.
fn step(
    grammar: &ISpGrammarBuilder,
    from: SPSTATEHANDLE,
    to: SPSTATEHANDLE,
    words: Option<&String>,
) -> Result<()> {
    let words = words.map(HSTRING::from);
    let words = words
        .as_ref()
        .map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr()));
    // SAFETY: the states are this grammar's, the text ends in zero and lives through the
    // call, and no property is given.
    unsafe {
        grammar.AddWordTransition(
            from,
            to,
            words,
            w!(" "),
            SPWT_LEXICAL,
            1.0,
            std::ptr::null(),
        )
    }
}

fn wait(context: &ISpRecoContext, stop: &AtomicBool) -> Result<Option<String>> {
    let since = Instant::now();
    while since.elapsed() < PATIENCE && !stop.load(Ordering::Relaxed) {
        // SAFETY: the context is live, and has an event since `SetNotifyWin32Event`.
        unsafe { context.WaitForNotifyEvent(LOOK_EVERY) }?;
        loop {
            let mut event = SPEVENT::default();
            let mut count = 0;
            // SAFETY: room for one event, and both outlive the call.
            unsafe { context.GetEvents(1, &raw mut event, &raw mut count) }?;
            if count == 0 {
                break;
            }
            // The kind is the lower half, what comes with it the upper one.
            let kind = event._bitfield & 0xffff;
            let with = event._bitfield >> 16;
            let LPARAM(object) = event.lParam;
            if with != SPET_LPARAM_IS_OBJECT.0 || object == 0 {
                continue;
            }
            // SAFETY: SAPI hands over an object it counted for the event; it's let go of
            // here, whatever it is.
            let object = unsafe { IUnknown::from_raw(object as *mut c_void) };
            if kind == SPEI_RECOGNITION.0 {
                return text(&object.cast()?).map(Some);
            }
        }
    }
    Ok(None)
}

fn text(result: &ISpRecoResult) -> Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: the result is live, and `text` outlives the call.
    unsafe { result.GetText(WHOLE, WHOLE, false, &raw mut text, None) }?;
    if text.is_null() {
        return Ok(String::new());
    }
    // SAFETY: SAPI gave a text that ends in zero.
    let said = unsafe { text.to_string() }.unwrap_or_default();
    // SAFETY: it's ours to free, once, by COM's own function.
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    Ok(said)
}
