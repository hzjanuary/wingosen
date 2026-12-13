//! The conversion key in Word: the letters that change are replaced where
//! they stand, through TSF, so each keeps its own style; Word undoes them in
//! one step. A paste through the clipboard gives the whole text the first
//! letter's style.
use windows::Win32::UI::TextServices::{ITfContext, ITfRange, TF_ANCHOR_END, TF_ANCHOR_START, TF_GRAVITY_BACKWARD, TF_GRAVITY_FORWARD};
use windows_core::Result;
use wingosen_typing::{ConvertMiss, ConvertSettings, Edit};

use crate::config;
use crate::edit;

/// Longer selections go through the clipboard: one edit session must not
/// hold the app for long.
const MAX_UNITS: usize = 100_000;

pub enum InPlace {
    Done,
    Miss(ConvertMiss),
    /// Not done here and nothing changed: use the clipboard.
    Clipboard,
}

/// Converts the selection of `ctx` in place, inside the edit session `ec`.
pub fn convert(ctx: &ITfContext, ec: u32, settings: &ConvertSettings) -> Result<InPlace> {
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
    // Every range is found and checked before anything changes: an app may
    // count hidden text or objects differently from the text it gives.
    let mut ranges = Vec::with_capacity(edits.len());
    for e in &edits {
        match range_of(&sel, ec, e, &units)? {
            Some(r) => ranges.push(r),
            None => {
                config::log("convert in place: ranges do not match the text");
                return Ok(InPlace::Clipboard);
            }
        }
    }
    // The selection grows over what is written at its ends, to stay over
    // the whole converted text.
    unsafe { sel.SetGravity(ec, TF_GRAVITY_BACKWARD, TF_GRAVITY_FORWARD)? };
    // From the end, so the ranges still to write do not move.
    for (i, (r, e)) in ranges.iter().zip(&edits).enumerate().rev() {
        if let Err(err) = replace(ctx, r, ec, &e.insert) {
            if i + 1 == edits.len() {
                config::log(&format!("convert in place: refused: {err:?}"));
                return Ok(InPlace::Clipboard);
            }
            config::log(&format!("convert in place: stopped after {} of {} edits", edits.len() - 1 - i, edits.len()));
            return Ok(InPlace::Done);
        }
    }
    let _ = select(ctx, ec, &sel);
    config::log(&format!("convert in place: {} edits in {} units", edits.len(), units.len()));
    Ok(InPlace::Done)
}

/// Writes `insert` just after the letters of `r`, the caret moved there
/// first, then deletes them: Word gives text written by an input method the
/// style at the caret, as when typing, and the default style when the caret
/// is elsewhere.
fn replace(ctx: &ITfContext, r: &ITfRange, ec: u32, insert: &str) -> Result<()> {
    let insert: Vec<u16> = insert.encode_utf16().collect();
    let after = unsafe { r.Clone()? };
    unsafe {
        // `r` must not grow over what is written at its end.
        r.SetGravity(ec, TF_GRAVITY_BACKWARD, TF_GRAVITY_BACKWARD)?;
        after.Collapse(ec, TF_ANCHOR_END)?;
        let _ = select(ctx, ec, &after);
        after.SetText(ec, 0, &insert)?;
        r.SetText(ec, 0, &[])
    }
}

/// The range of `e` inside `sel`, when it holds the text `e` replaces.
fn range_of(sel: &ITfRange, ec: u32, e: &Edit, units: &[u16]) -> Result<Option<ITfRange>> {
    let r = unsafe { sel.Clone()? };
    let (start, end) = (e.start as i32, (e.start + e.len) as i32);
    let mut moved = 0i32;
    unsafe {
        r.Collapse(ec, TF_ANCHOR_START)?;
        r.ShiftEnd(ec, end, &mut moved, std::ptr::null())?;
        if moved != end {
            return Ok(None);
        }
        r.ShiftStart(ec, start, &mut moved, std::ptr::null())?;
        if moved != start {
            return Ok(None);
        }
    }
    let expected = String::from_utf16_lossy(&units[e.start..e.start + e.len]);
    Ok((edit::read(&r, ec, e.len + 1)? == expected).then_some(r))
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
