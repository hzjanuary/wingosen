//! The conversion key in Word: the letters that change are replaced where
//! they stand, through TSF, so each keeps its own style; Word undoes them in
//! one step. A paste through the clipboard gives the whole text the first
//! letter's style. A tone key typed inside a word rewrites it here too.
use windows::Win32::UI::TextServices::{ITfContext, ITfRange, TF_ANCHOR_END, TF_ANCHOR_START, TF_GRAVITY_BACKWARD, TF_GRAVITY_FORWARD, TF_ST_CORRECTION};
use windows_core::Result;
use wingosen_typing::{ConvertMiss, ConvertSettings, Edit};

use crate::config;
use crate::edit;

/// Longer selections, or ones needing more edits, go through the
/// clipboard: one edit session must not hold the app for long.
const MAX_UNITS: usize = 100_000;
const MAX_EDITS: usize = 5_000;


pub enum InPlace {
    Done,
    Miss(ConvertMiss),
    /// Not done here and nothing changed: use the clipboard.
    Clipboard,
}

/// Converts the selection of `ctx` in place, inside the edit session `ec`.
pub fn convert(ctx: &ITfContext, ec: u32, settings: &ConvertSettings) -> Result<InPlace> {
    if edit::selection_count(ctx, ec)? > 1 {
        return Ok(InPlace::Miss(ConvertMiss::ManySelections));
    }
    let Some(sel) = edit::selection(ctx, ec)? else { return Ok(InPlace::Clipboard) };
    if edit::is_empty(&sel, ec)? {
        return Ok(InPlace::Miss(ConvertMiss::NothingCopied));
    }
    let text = edit::read(&sel, ec, MAX_UNITS + 1)?;
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() > MAX_UNITS {
        return Ok(InPlace::Clipboard);
    }
    if wingosen_typing::not_in_source(&text, settings) {
        return Ok(InPlace::Miss(ConvertMiss::NotInSource { from: settings.from.clone() }));
    }
    let Some(edits) = wingosen_typing::in_place_edits(&text, settings) else {
        return Ok(InPlace::Miss(ConvertMiss::Unchanged { from: settings.from.clone() }));
    };
    if edits.len() > MAX_EDITS {
        return Ok(InPlace::Clipboard);
    }
    // Objects are kept out of the edits, but one edit over the whole text
    // (title or sentence case) can hold one. Pasting through the clipboard
    // would drop it too: a paste of text alone.
    if edits.iter().any(|e| String::from_utf16_lossy(&units[e.start..e.start + e.len]).contains(wingosen_typing::OBJECT)) {
        return Ok(InPlace::Miss(ConvertMiss::HasObject));
    }
    // Every range is found and checked before anything changes: an app may
    // count hidden text or objects differently from the text it gives.
    let Some(ranges) = ranges_of(&sel, ec, &edits, &units)? else {
        config::log("convert in place: ranges do not match the text");
        return Ok(InPlace::Clipboard);
    };
    // The selection grows over what is written at its ends, to stay over
    // the whole converted text.
    unsafe { sel.SetGravity(ec, TF_GRAVITY_BACKWARD, TF_GRAVITY_FORWARD)? };
    // From the end, so the ranges still to write do not move.
    for (i, (r, e)) in ranges.iter().zip(&edits).enumerate().rev() {
        if let Err(err) = replace(ctx, r, ec, &e.insert).map(drop) {
            // The selection back as it was, for the clipboard route or the user.
            let _ = select(ctx, ec, &sel);
            // Not the clipboard route: Word may have copied the selection
            // already, which that route would keep as the user's.
            if i + 1 == edits.len() {
                config::log(&format!("convert in place: refused: {err:?}"));
                return Ok(InPlace::Miss(ConvertMiss::Refused));
            }
            config::log(&format!("convert in place: stopped after {} of {} edits", edits.len() - 1 - i, edits.len()));
            return Ok(InPlace::Done);
        }
    }
    let _ = select(ctx, ec, &sel);
    config::log(&format!("convert in place: {} edits in {} units", edits.len(), units.len()));
    Ok(InPlace::Done)
}

/// Writes `new` over `old`, the text right before the caret, inside the
/// edit session `ec`: only the letters that change, each where it stands
/// (`replace`), so the letters kept keep their style and the new ones take
/// the style of the letter they replace. None when nothing was written, the
/// text before the caret not being exactly `old`; else whether the text read
/// back ends with `new`, the caret after it.
pub fn rewrite_before(ctx: &ITfContext, ec: u32, old: &str, new: &str) -> Result<Option<bool>> {
    let Some(sel) = edit::selection(ctx, ec)? else { return Ok(None) };
    if !edit::is_empty(&sel, ec)? {
        return Ok(None);
    }
    let units: Vec<u16> = old.encode_utf16().collect();
    let whole = unsafe { sel.Clone()? };
    let mut moved = 0i32;
    unsafe { whole.ShiftStart(ec, -(units.len() as i32), &mut moved, std::ptr::null())? };
    // The app may have changed the text since (Word's AutoCorrect): then
    // nothing is written.
    if moved != -(units.len() as i32) || edit::read(&whole, ec, units.len() + 1)? != old {
        return Ok(None);
    }
    let edits = wingosen_typing::letter_edits(old, new);
    let Some(ranges) = ranges_of(&whole, ec, &edits, &units)? else { return Ok(None) };
    // `whole` grows over what is written at its end, to end at the caret.
    unsafe { whole.SetGravity(ec, TF_GRAVITY_BACKWARD, TF_GRAVITY_FORWARD)? };
    match replace_letters(ctx, ec, &ranges, &edits, &units)? {
        Letters::Written => {}
        Letters::Refused => {
            // Nothing written: the caret back where it was, at the end of
            // `whole`, after `replace` moved it.
            let _ = caret_after(ctx, ec, &whole);
            return Ok(None);
        }
        Letters::TakenBack => {
            // Still written: the app may have copied the edits, and the word
            // is read afresh.
            let _ = caret_after(ctx, ec, &whole);
            return Ok(Some(false));
        }
    }
    // Written: a caret not placed only fails the check.
    if let Err(e) = caret_after(ctx, ec, &whole) {
        config::log(&format!("rewrite in place: caret not moved: {e:?}"));
        return Ok(Some(false));
    }
    let back = match edit::selection(ctx, ec) {
        Ok(Some(sel)) => edit::text_before(&sel, ec, units.len().max(new.encode_utf16().count()) + 1).unwrap_or_default(),
        _ => String::new(),
    };
    Ok(Some(back.ends_with(new)))
}

/// What `replace_letters` did.
enum Letters {
    Written,
    /// The first edit was refused.
    Refused,
    /// A later one was, and those made were taken back.
    TakenBack,
}

/// Makes each of `edits` in its range with `replace`. Fails only before
/// anything is written.
fn replace_letters(ctx: &ITfContext, ec: u32, ranges: &[ITfRange], edits: &[Edit], units: &[u16]) -> Result<Letters> {
    // From the start: each new letter is then written before an old one,
    // as the conversion key does. From the end, a replaced letter next to
    // one just written took the new one's style in Word ("uo" gave "ườ"
    // both in o's colour). A range still to write keeps text written at its
    // start out of it.
    for r in ranges {
        unsafe { r.SetGravity(ec, TF_GRAVITY_FORWARD, TF_GRAVITY_BACKWARD)? };
    }
    let mut written = Vec::with_capacity(edits.len());
    for (r, e) in ranges.iter().zip(edits) {
        match replace(ctx, r, ec, &e.insert) {
            Ok(new) => written.push((new, &units[e.start..e.start + e.len])),
            Err(err) => {
                config::log(&format!("rewrite in place: refused after {} of {} edits: {err:?}", written.len(), edits.len()));
                for (new, old) in &written {
                    let _ = replace(ctx, new, ec, &String::from_utf16_lossy(old));
                }
                return Ok(if written.is_empty() { Letters::Refused } else { Letters::TakenBack });
            }
        }
    }
    Ok(Letters::Written)
}

/// What `rewrite_word` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rewrite {
    /// Nothing tried: the text around the caret is not the word.
    NotWritten,
    /// Tried, but the field shows the old word still, the caret where it was.
    Unchanged,
    /// Written, read back, the caret put back.
    Done,
    /// Written, but the word or the caret could not be shown to be right.
    Unverified,
}

impl Rewrite {
    /// Whether the key is spent: the text may have changed.
    pub fn written(self) -> bool {
        matches!(self, Rewrite::Done | Rewrite::Unverified)
    }
}

/// How `rewrite_word` writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Over the letters that change, where the field takes such edits.
    InPlace,
    /// The same in Word, so the new letters keep the style of the old ones
    /// (`replace`).
    Styled,
}

/// Writes `new` over the word around the caret, `before` it and `after` it,
/// inside the edit session `ec`, and puts the caret `caret` UTF-16 units into
/// `new`: a tone key typed inside a word. Only the letters that change are
/// written, so the caret and the text around stay where they are. Fails
/// only before anything is written.
pub fn rewrite_word(ctx: &ITfContext, ec: u32, how: How, before: &str, after: &str, new: &str, caret: usize) -> Result<Rewrite> {
    let Some(whole) = word_around(ctx, ec, before, after)? else { return Ok(Rewrite::NotWritten) };
    let old = format!("{before}{after}");
    let units: Vec<u16> = old.encode_utf16().collect();
    let edits = match how {
        // One edit over all the letters that change: a field that refuses a
        // second edit would leave half a change.
        How::InPlace => wingosen_typing::one_edit(&old, new).into_iter().collect(),
        How::Styled => wingosen_typing::letter_edits(&old, new),
    };
    if edits.is_empty() {
        return Ok(Rewrite::NotWritten);
    }
    let Some(ranges) = ranges_of(&whole, ec, &edits, &units)? else { return Ok(Rewrite::NotWritten) };
    // `whole` grows over what is written at its ends, to stay over the word.
    unsafe { whole.SetGravity(ec, TF_GRAVITY_BACKWARD, TF_GRAVITY_FORWARD)? };
    match how {
        How::InPlace => {
            for (r, e) in ranges.iter().zip(&edits) {
                let text: Vec<u16> = e.insert.encode_utf16().collect();
                if let Err(err) = unsafe { r.SetText(ec, TF_ST_CORRECTION, &text) } {
                    config::log(&format!("retone: refused: {err:?}"));
                }
            }
        }
        How::Styled => drop(replace_letters(ctx, ec, &ranges, &edits, &units)?),
    }
    // From here on nothing fails: the text may have changed, also by an edit
    // refused and not wholly taken back.
    let shown = edit::read(&whole, ec, units.len().max(new.encode_utf16().count()) + 1).ok();
    if shown.as_deref() == Some(old.as_str()) {
        // A field may refuse the caret too, which may not have moved.
        let units = before.encode_utf16().count();
        let back = matches!(put_caret(ctx, ec, &whole, units), Ok(true)) || matches!(caret_in(ctx, ec, &whole, units), Ok(true));
        return Ok(if back { Rewrite::Unchanged } else { Rewrite::Unverified });
    }
    if !matches!(put_caret(ctx, ec, &whole, caret), Ok(true)) {
        config::log("retone: caret not placed");
        return Ok(Rewrite::Unverified);
    }
    Ok(if shown.as_deref() == Some(new) { Rewrite::Done } else { Rewrite::Unverified })
}

/// The word around the caret, if it is still `before` and `after` it and the
/// only selection; None otherwise.
pub fn word_around(ctx: &ITfContext, ec: u32, before: &str, after: &str) -> Result<Option<ITfRange>> {
    if edit::selection_count(ctx, ec)? != 1 {
        return Ok(None);
    }
    let Some(sel) = edit::selection(ctx, ec)? else { return Ok(None) };
    if !edit::is_empty(&sel, ec)? {
        return Ok(None);
    }
    let (back, ahead) = (before.encode_utf16().count() as i32, after.encode_utf16().count() as i32);
    let whole = unsafe { sel.Clone()? };
    let mut moved = 0i32;
    unsafe {
        whole.ShiftStart(ec, -back, &mut moved, std::ptr::null())?;
        if moved != -back {
            return Ok(None);
        }
        whole.ShiftEnd(ec, ahead, &mut moved, std::ptr::null())?;
        if moved != ahead {
            return Ok(None);
        }
    }
    if edit::read(&whole, ec, (back + ahead) as usize + 1)? != format!("{before}{after}") {
        return Ok(None);
    }
    // Still the whole word: nothing joined it at either end since it was read.
    let joins = |c: Option<char>| c.is_some_and(wingosen_typing::joins_word);
    if joins(edit::text_before(&whole, ec, 2)?.chars().next_back()) || joins(edit::char_after(&whole, ec)?) {
        return Ok(None);
    }
    Ok(Some(whole))
}

/// The place `units` into `word`; None when it has fewer.
fn place_in(ec: u32, word: &ITfRange, units: usize) -> Result<Option<ITfRange>> {
    let at = unsafe { word.Clone()? };
    let mut moved = 0i32;
    unsafe {
        at.Collapse(ec, TF_ANCHOR_START)?;
        at.ShiftStart(ec, units as i32, &mut moved, std::ptr::null())?;
        at.Collapse(ec, TF_ANCHOR_START)?;
    }
    Ok((moved == units as i32).then_some(at))
}

/// Puts the caret `units` into `word`; false when it has fewer.
fn put_caret(ctx: &ITfContext, ec: u32, word: &ITfRange, units: usize) -> Result<bool> {
    Ok(place_in(ec, word, units)?.is_some_and(|at| select(ctx, ec, &at).is_ok()))
}

/// Whether the caret is `units` into `word`, nothing selected.
fn caret_in(ctx: &ITfContext, ec: u32, word: &ITfRange, units: usize) -> Result<bool> {
    let (Some(at), Some(sel)) = (place_in(ec, word, units)?, edit::selection(ctx, ec)?) else { return Ok(false) };
    Ok(edit::is_empty(&sel, ec)? && unsafe { sel.IsEqualStart(ec, &at, TF_ANCHOR_START)? }.as_bool())
}

fn caret_after(ctx: &ITfContext, ec: u32, range: &ITfRange) -> Result<()> {
    let end = unsafe { range.Clone()? };
    unsafe { end.Collapse(ec, TF_ANCHOR_END)? };
    select(ctx, ec, &end)
}

/// Writes `insert` just after the letters of `r`, the caret moved there
/// first, then deletes them: Word gives text written by an input method the
/// style at the caret, as when typing, and the default style when the caret
/// is elsewhere.
/// The range of what was written is returned, to take it back.
fn replace(ctx: &ITfContext, r: &ITfRange, ec: u32, insert: &str) -> Result<ITfRange> {
    let insert: Vec<u16> = insert.encode_utf16().collect();
    let after = unsafe { r.Clone()? };
    unsafe {
        // `r` must not grow over what is written at its end.
        r.SetGravity(ec, TF_GRAVITY_BACKWARD, TF_GRAVITY_BACKWARD)?;
        after.Collapse(ec, TF_ANCHOR_END)?;
        let _ = select(ctx, ec, &after);
        after.SetText(ec, 0, &insert)?;
        if let Err(err) = r.SetText(ec, 0, &[]) {
            // Not both the old letters and the new: take the new ones out.
            let _ = after.SetText(ec, 0, &[]);
            return Err(err);
        }
        Ok(after)
    }
}

/// The range of each edit inside `sel`, each holding the text it replaces;
/// None when the app counts positions otherwise than the text it gave (hidden
/// text). Found walking forward once, not from the start for each edit.
fn ranges_of(sel: &ITfRange, ec: u32, edits: &[Edit], units: &[u16]) -> Result<Option<Vec<ITfRange>>> {
    let mut moved = 0i32;
    // The whole selection must span exactly the text read from it.
    let end = unsafe { sel.Clone()? };
    unsafe {
        end.Collapse(ec, TF_ANCHOR_START)?;
        end.ShiftEnd(ec, units.len() as i32, &mut moved, std::ptr::null())?;
        if moved != units.len() as i32 || !end.IsEqualEnd(ec, sel, TF_ANCHOR_END)?.as_bool() {
            return Ok(None);
        }
    }
    let cursor = unsafe { sel.Clone()? };
    unsafe { cursor.Collapse(ec, TF_ANCHOR_START)? };
    let mut at = 0usize;
    let mut ranges = Vec::with_capacity(edits.len());
    for e in edits {
        let step = (e.start - at) as i32;
        unsafe {
            cursor.ShiftStart(ec, step, &mut moved, std::ptr::null())?;
            if moved != step {
                return Ok(None);
            }
            cursor.Collapse(ec, TF_ANCHOR_START)?;
        }
        at = e.start;
        let r = unsafe { cursor.Clone()? };
        unsafe {
            r.ShiftEnd(ec, e.len as i32, &mut moved, std::ptr::null())?;
            if moved != e.len as i32 {
                return Ok(None);
            }
        }
        let expected = String::from_utf16_lossy(&units[e.start..e.start + e.len]);
        if edit::read(&r, ec, e.len + 1)? != expected {
            return Ok(None);
        }
        ranges.push(r);
    }
    Ok(Some(ranges))
}

fn select(ctx: &ITfContext, ec: u32, range: &ITfRange) -> Result<()> {
    use std::mem::ManuallyDrop;
    use windows::Win32::UI::TextServices::{TF_AE_END, TF_SELECTION, TF_SELECTIONSTYLE};
    let mut sel = TF_SELECTION {
        range: ManuallyDrop::new(Some(range.clone())),
        style: TF_SELECTIONSTYLE { ase: TF_AE_END, fInterimChar: false.into() },
    };
    let r = unsafe { ctx.SetSelection(ec, std::slice::from_ref(&sel)) };
    unsafe { ManuallyDrop::drop(&mut sel.range) };
    r
}
