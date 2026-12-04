//! The text service. Letter keys that only append a letter go to the app
//! untouched; a key that changes the word (a tone or a vowel mark) is eaten
//! and the word is rewritten in place. The document is the source of truth:
//! after every edit the word left of the caret is read back (`OnEndEdit`) and
//! the engine is brought in step with it.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Variant::VT_I4;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::TextServices::{
    GUID_COMPARTMENT_KEYBOARD_DISABLED, GUID_COMPARTMENT_KEYBOARD_OPENCLOSE, ITfCompartmentMgr,
    ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl, ITfContext,
    ITfContextComposition, ITfDocumentMgr, ITfEditRecord, ITfKeyEventSink, ITfKeyEventSink_Impl,
    ITfKeystrokeMgr, ITfSource, ITfTextEditSink, ITfTextEditSink_Impl, ITfTextInputProcessor,
    ITfTextInputProcessor_Impl, ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl,
    ITfThreadMgr, ITfThreadMgrEventSink, ITfThreadMgrEventSink_Impl, TF_ANCHOR_END,
    TF_ES_READ, TF_ES_READWRITE, TF_ES_SYNC, TF_ST_CORRECTION, TS_SD_READONLY, TS_SS_TRANSITORY,
};
use windows_core::{BOOL, GUID, IUnknown, IUnknownImpl, Interface, Ref, Result, implement};
use wingosen_typing::{MAX_WORD_CHARS, Word, is_word_char, suffix_edit, trailing_word};

use crate::config::{self, EditMode};
use crate::edit::{self, EditSession};
use crate::guard;
use crate::sta::Sta;

/// How far back to read for the current word, in UTF-16 units: one more than
/// the longest word so an over-long run of letters can be recognised.
const READ_BACK: usize = MAX_WORD_CHARS + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    /// Let the app handle the key.
    Pass,
    /// Type this letter through the engine.
    Letter(char),
    /// Backspace inside an open composition.
    Back,
    /// Finish the open composition, then let the app handle the key.
    EndComposition,
}

struct Inner {
    thread_mgr: Option<ITfThreadMgr>,
    tid: u32,
    thread_mgr_cookie: Option<u32>,
    edit_sink: Option<(ITfSource, u32)>,
    word: Word,
    mode: EditMode,
    /// Contexts (by object address) that refused an in-place edit; they use a
    /// composition from then on.
    no_in_place: HashSet<usize>,
    /// Contexts where an in-place edit was read back correctly.
    verified: HashSet<usize>,
    composition: Option<ITfComposition>,
    /// Set once the first key after a focus change has been logged.
    key_seen: bool,
}

#[implement(
    ITfTextInputProcessorEx,
    ITfTextInputProcessor,
    ITfKeyEventSink,
    ITfThreadMgrEventSink,
    ITfTextEditSink,
    ITfCompositionSink,
    Agile = false
)]
pub struct TextService {
    inner: Sta<Inner>,
}

impl TextService {
    pub fn new() -> Self {
        TextService {
            inner: Sta::new(Inner {
                thread_mgr: None,
                tid: 0,
                thread_mgr_cookie: None,
                edit_sink: None,
                word: Word::new(),
                mode: EditMode::Auto,
                no_in_place: HashSet::new(),
                verified: HashSet::new(),
                composition: None,
                key_seen: false,
            }),
        }
    }
}

fn key_down(vk: u16) -> bool {
    (unsafe { GetKeyState(vk as i32) }) < 0
}

fn letter_for(vk: usize) -> Option<char> {
    if !(0x41..=0x5A).contains(&vk) {
        return None;
    }
    let lower = (b'a' + (vk - 0x41) as u8) as char;
    let caps = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0;
    let upper = key_down(VK_SHIFT.0) != caps;
    Some(if upper { lower.to_ascii_uppercase() } else { lower })
}

fn modifier_down() -> bool {
    [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| key_down(k.0))
}

fn read_only(ctx: &ITfContext) -> bool {
    unsafe { ctx.GetStatus() }.map(|s| s.dwDynamicFlags & TS_SD_READONLY != 0).unwrap_or(true)
}

fn ctx_id(ctx: &ITfContext) -> usize {
    ctx.as_raw() as usize
}

fn utf16_len_of_last_chars(s: &str, chars: usize) -> usize {
    s.chars().rev().take(chars).map(char::len_utf16).sum()
}

impl TextService_Impl {
    fn uses_composition(&self, ctx: &ITfContext) -> bool {
        let inner = self.inner.borrow();
        match inner.mode {
            EditMode::Composition => true,
            EditMode::InPlace => false,
            EditMode::Auto => inner.no_in_place.contains(&ctx_id(ctx)),
        }
    }

    fn plan(&self, ctx: &ITfContext, vk: usize) -> Plan {
        let composing = self.inner.borrow().composition.is_some();
        if modifier_down() {
            return if composing { Plan::EndComposition } else { Plan::Pass };
        }
        let letter = letter_for(vk);
        if self.uses_composition(ctx) {
            return match letter {
                Some(ch) if !read_only(ctx) => Plan::Letter(ch),
                _ if composing && vk == VK_BACK.0 as usize => Plan::Back,
                _ if composing => Plan::EndComposition,
                _ => Plan::Pass,
            };
        }
        if composing {
            return Plan::EndComposition;
        }
        match letter {
            Some(_) if read_only(ctx) => {
                config::log("letter passed: context is read-only or has no status");
                Plan::Pass
            }
            // The first letter in a new context is typed by us as a probe:
            // its read-back shows whether the app exposes its text at all.
            Some(ch) if !self.inner.borrow().verified.contains(&ctx_id(ctx)) => {
                config::detail("letter: probe in a new context");
                Plan::Letter(ch)
            }
            Some(ch) if self.inner.borrow_mut().word.would_change(ch) => {
                config::detail("letter: changes the word");
                Plan::Letter(ch)
            }
            Some(_) => {
                config::detail("letter: appends, passed to the app");
                Plan::Pass
            }
            None => Plan::Pass,
        }
    }

    /// Runs `body` in a synchronous read/write edit session. Returns false
    /// when the app does not grant one.
    fn edit(&self, ctx: &ITfContext, flags_rw: bool, body: impl FnOnce(u32) -> Result<()> + 'static) -> bool {
        let tid = self.inner.borrow().tid;
        let flags = if flags_rw { TF_ES_SYNC | TF_ES_READWRITE } else { TF_ES_SYNC | TF_ES_READ };
        match unsafe { ctx.RequestEditSession(tid, &EditSession::new(body), flags) } {
            Ok(hr) if hr.is_ok() => true,
            Ok(hr) => {
                config::log(&format!("edit session refused: {hr:?}"));
                false
            }
            Err(e) => {
                config::log(&format!("RequestEditSession failed: {e:?}"));
                false
            }
        }
    }

    fn type_in_place(&self, ctx: &ITfContext, ch: char) -> bool {
        let this = self.to_object();
        let ctx2 = ctx.clone();
        let eaten = Rc::new(Cell::new(false));
        let eaten2 = eaten.clone();
        let ran = self.edit(ctx, true, move |ec| {
            let Some(sel) = edit::selection(&ctx2, ec)? else {
                config::log("in-place: no selection");
                this.refuse_in_place(&ctx2);
                return Ok(());
            };
            if !edit::is_empty(&sel, ec)? {
                config::log("in-place: selection not empty");
                return Ok(());
            }
            if edit::char_after(&sel, ec)?.is_some_and(is_word_char) {
                // Mid-word: leave the letter to the app.
                config::detail("in-place: letter after the caret, left to the app");
                return Ok(());
            }
            let text = match edit::text_before(&sel, ec, READ_BACK) {
                Ok(t) => t,
                Err(e) => {
                    config::log(&format!("in-place: cannot read text: {e:?}"));
                    this.refuse_in_place(&ctx2);
                    return Ok(());
                }
            };
            let Some(before) = trailing_word(&text) else {
                config::detail("in-place: no word before the caret");
                return Ok(());
            };

            let new = this.inner.borrow_mut().word.type_key(ch, before).to_owned();
            let (del_chars, insert) = suffix_edit(before, &new);
            let delete = utf16_len_of_last_chars(before, del_chars);
            if let Err(e) = edit::replace_before(&ctx2, ec, &sel, delete, insert, TF_ST_CORRECTION) {
                config::log(&format!("in-place edit failed: {e:?}"));
                this.refuse_in_place(&ctx2);
                return Ok(());
            }
            eaten2.set(true);
            // Read back: an app that ignores the edit or hides its text gets
            // a composition from the next key on.
            let back = match edit::selection(&ctx2, ec)? {
                Some(sel) => edit::text_before(&sel, ec, READ_BACK).unwrap_or_default(),
                None => String::new(),
            };
            if back.ends_with(&new) {
                config::detail("in-place: written and read back");
                this.inner.borrow_mut().verified.insert(ctx_id(&ctx2));
            } else {
                config::log(&format!("read-back mismatch: wrote {new:?}, found {back:?}"));
                this.refuse_in_place(&ctx2);
            }
            Ok(())
        });
        ran && eaten.get()
    }

    fn refuse_in_place(&self, ctx: &ITfContext) {
        let mut inner = self.inner.borrow_mut();
        if inner.mode == EditMode::Auto {
            inner.no_in_place.insert(ctx_id(ctx));
            config::log("context switched to composition");
        }
    }

    fn type_in_composition(&self, ctx: &ITfContext, ch: char) -> bool {
        let this = self.to_object();
        let ctx2 = ctx.clone();
        let eaten = Rc::new(Cell::new(false));
        let eaten2 = eaten.clone();
        let ran = self.edit(ctx, true, move |ec| {
            let comp = this.inner.borrow().composition.clone();
            let comp = match comp {
                Some(c) => c,
                None => {
                    let Some(sel) = edit::selection(&ctx2, ec)? else { return Ok(()) };
                    let cc: ITfContextComposition = ctx2.cast()?;
                    let sink: ITfCompositionSink = this.to_interface();
                    let c = unsafe { cc.StartComposition(ec, &sel, &sink)? };
                    let mut inner = this.inner.borrow_mut();
                    inner.word.reset();
                    inner.composition = Some(c.clone());
                    c
                }
            };
            let new = {
                let mut inner = this.inner.borrow_mut();
                let shown = inner.word.shown().to_owned();
                inner.word.type_key(ch, &shown).to_owned()
            };
            set_composition_text(&ctx2, ec, &comp, &new)?;
            eaten2.set(true);
            Ok(())
        });
        ran && eaten.get()
    }

    fn composition_backspace(&self, ctx: &ITfContext) -> bool {
        let this = self.to_object();
        let ctx2 = ctx.clone();
        self.edit(ctx, true, move |ec| {
            let Some(comp) = this.inner.borrow().composition.clone() else { return Ok(()) };
            let mut shorter = this.inner.borrow().word.shown().to_owned();
            shorter.pop();
            this.inner.borrow_mut().word.sync(&shorter);
            set_composition_text(&ctx2, ec, &comp, &shorter)?;
            if shorter.is_empty() {
                this.finish_composition(ec);
            }
            Ok(())
        })
    }

    fn end_composition(&self, ctx: &ITfContext) {
        let this = self.to_object();
        self.edit(ctx, true, move |ec| {
            this.finish_composition(ec);
            Ok(())
        });
    }

    fn finish_composition(&self, ec: u32) {
        let comp = {
            let mut inner = self.inner.borrow_mut();
            inner.word.reset();
            inner.composition.take()
        };
        if let Some(c) = comp {
            let _ = unsafe { c.EndComposition(ec) };
        }
    }

    fn attach_edit_sink(&self, ctx: Option<ITfContext>) {
        let old = self.inner.borrow_mut().edit_sink.take();
        if let Some((source, cookie)) = old {
            let _ = unsafe { source.UnadviseSink(cookie) };
        }
        let Some(ctx) = ctx else { return };
        let Ok(source) = ctx.cast::<ITfSource>() else { return };
        let sink: ITfTextEditSink = self.to_interface();
        let Ok(unknown) = sink.cast::<IUnknown>() else { return };
        match unsafe { source.AdviseSink(&ITfTextEditSink::IID, &unknown) } {
            Ok(cookie) => self.inner.borrow_mut().edit_sink = Some((source, cookie)),
            Err(e) => config::log(&format!("text edit sink not available: {e:?}")),
        }
    }

    fn focus_changed(&self, doc: Option<&ITfDocumentMgr>) {
        {
            let mut inner = self.inner.borrow_mut();
            inner.word.reset();
            inner.composition = None;
            inner.key_seen = false;
        }
        let ctx = doc.and_then(|d| unsafe { d.GetTop() }.ok());
        let open = self.inner.borrow().thread_mgr.as_ref().and_then(|tm| {
            compartment(&tm.cast().ok()?, &GUID_COMPARTMENT_KEYBOARD_OPENCLOSE)
        });
        let disabled = ctx
            .as_ref()
            .and_then(|c| compartment(&c.cast().ok()?, &GUID_COMPARTMENT_KEYBOARD_DISABLED));
        // Transitory contexts are the ones Windows builds for apps that only
        // speak IMM32; their text is a stand-in, not the app's document.
        let transitory = ctx
            .as_ref()
            .and_then(|c| unsafe { c.GetStatus() }.ok())
            .map(|s| s.dwStaticFlags & TS_SS_TRANSITORY != 0);
        config::log(&format!(
            "focus: document {}, context {}, transitory {transitory:?}, keyboard open {open:?}, disabled {disabled:?}",
            yes_no(doc.is_some()),
            yes_no(ctx.is_some())
        ));
        self.attach_edit_sink(ctx);
    }
}

/// Reads an integer TSF compartment; None when it is unset.
fn compartment(mgr: &ITfCompartmentMgr, id: &GUID) -> Option<i32> {
    let value = unsafe { mgr.GetCompartment(id).ok()?.GetValue().ok()? };
    let v = unsafe { &value.Anonymous.Anonymous };
    (v.vt == VT_I4).then(|| unsafe { v.Anonymous.lVal })
}

fn yes_no(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

fn set_composition_text(ctx: &ITfContext, ec: u32, comp: &ITfComposition, text: &str) -> Result<()> {
    let range = unsafe { comp.GetRange()? };
    let wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        range.SetText(ec, 0, &wide)?;
        range.Collapse(ec, TF_ANCHOR_END)?;
    }
    edit::set_caret(ctx, ec, &range)
}

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(&self, ptim: Ref<ITfThreadMgr>, tid: u32) -> Result<()> {
        self.ActivateEx(ptim, tid, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        guard("Deactivate", || {
            self.attach_edit_sink(None);
            let (tm, tid, cookie) = {
                let mut inner = self.inner.borrow_mut();
                inner.composition = None;
                inner.word.reset();
                (inner.thread_mgr.take(), inner.tid, inner.thread_mgr_cookie.take())
            };
            if let Some(tm) = tm {
                if let Ok(km) = tm.cast::<ITfKeystrokeMgr>() {
                    let _ = unsafe { km.UnadviseKeyEventSink(tid) };
                }
                if let (Some(cookie), Ok(source)) = (cookie, tm.cast::<ITfSource>()) {
                    let _ = unsafe { source.UnadviseSink(cookie) };
                }
            }
            config::log("deactivated");
            Ok(())
        })
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(&self, ptim: Ref<ITfThreadMgr>, tid: u32, flags: u32) -> Result<()> {
        guard("ActivateEx", || {
            let tm = ptim.ok()?.clone();
            {
                let mut inner = self.inner.borrow_mut();
                inner.thread_mgr = Some(tm.clone());
                inner.tid = tid;
                inner.mode = config::edit_mode();
            }
            let km: ITfKeystrokeMgr = tm.cast()?;
            let key_sink: ITfKeyEventSink = self.to_interface();
            unsafe { km.AdviseKeyEventSink(tid, &key_sink, true)? };

            let source: ITfSource = tm.cast()?;
            let tm_sink: ITfThreadMgrEventSink = self.to_interface();
            let unknown: IUnknown = tm_sink.cast()?;
            let cookie = unsafe { source.AdviseSink(&ITfThreadMgrEventSink::IID, &unknown)? };
            self.inner.borrow_mut().thread_mgr_cookie = Some(cookie);

            let focus = unsafe { tm.GetFocus() }.ok();
            self.focus_changed(focus.as_ref());
            config::log(&format!("activated, mode {:?}, flags {flags:#x}", self.inner.borrow().mode));
            Ok(())
        })
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, foreground: BOOL) -> Result<()> {
        guard("OnSetFocus", || {
            if foreground.as_bool() {
                self.inner.borrow_mut().word.reset();
            }
            Ok(())
        })
    }

    fn OnTestKeyDown(&self, pic: Ref<ITfContext>, wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        guard("OnTestKeyDown", || {
            if !std::mem::replace(&mut self.inner.borrow_mut().key_seen, true) {
                config::log(&format!("first key after focus, context {}", yes_no(pic.is_some())));
            }
            let Some(ctx) = pic.as_ref() else {
                if letter_for(wparam.0).is_some() {
                    config::log("letter key without a context");
                }
                return Ok(false.into());
            };
            Ok((self.plan(ctx, wparam.0) != Plan::Pass).into())
        })
    }

    fn OnKeyDown(&self, pic: Ref<ITfContext>, wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        guard("OnKeyDown", || {
            let Some(ctx) = pic.as_ref() else { return Ok(false.into()) };
            let eaten = match self.plan(ctx, wparam.0) {
                Plan::Pass => false,
                Plan::Letter(ch) if self.uses_composition(ctx) => self.type_in_composition(ctx, ch),
                Plan::Letter(ch) => self.type_in_place(ctx, ch),
                Plan::Back => self.composition_backspace(ctx),
                Plan::EndComposition => {
                    self.end_composition(ctx);
                    false
                }
            };
            Ok(eaten.into())
        })
    }

    fn OnTestKeyUp(&self, _pic: Ref<ITfContext>, _w: WPARAM, _l: LPARAM) -> Result<BOOL> {
        Ok(false.into())
    }

    fn OnKeyUp(&self, _pic: Ref<ITfContext>, _w: WPARAM, _l: LPARAM) -> Result<BOOL> {
        Ok(false.into())
    }

    fn OnPreservedKey(&self, _pic: Ref<ITfContext>, _guid: *const GUID) -> Result<BOOL> {
        Ok(false.into())
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(&self, _pdim: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _pdim: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnSetFocus(&self, focus: Ref<ITfDocumentMgr>, _prev: Ref<ITfDocumentMgr>) -> Result<()> {
        guard("ThreadMgr OnSetFocus", || {
            self.focus_changed(focus.as_ref());
            Ok(())
        })
    }

    fn OnPushContext(&self, _pic: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }

    fn OnPopContext(&self, _pic: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }
}

impl ITfTextEditSink_Impl for TextService_Impl {
    fn OnEndEdit(&self, pic: Ref<ITfContext>, ec: u32, _record: Ref<ITfEditRecord>) -> Result<()> {
        guard("OnEndEdit", || {
            let Some(ctx) = pic.as_ref() else { return Ok(()) };
            let Ok(mut inner) = self.inner.try_borrow_mut() else { return Ok(()) };
            if inner.composition.is_some() {
                return Ok(());
            }
            let before = match edit::selection(ctx, ec)? {
                Some(sel) if edit::is_empty(&sel, ec)? => edit::text_before(&sel, ec, READ_BACK)?,
                _ => String::new(),
            };
            match trailing_word(&before) {
                Some(w) => {
                    config::detail(&format!("end edit: word of {} chars before the caret", w.chars().count()));
                    inner.word.sync(w)
                }
                None => {
                    config::detail("end edit: no word before the caret");
                    inner.word.reset()
                }
            }
            Ok(())
        })
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    fn OnCompositionTerminated(&self, _ec: u32, _comp: Ref<ITfComposition>) -> Result<()> {
        guard("OnCompositionTerminated", || {
            let mut inner = self.inner.borrow_mut();
            inner.composition = None;
            inner.word.reset();
            Ok(())
        })
    }
}
