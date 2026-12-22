//! Prints the window as Narrator's own library sees it: dump [focus | name of a field to give the focus].
#![cfg(windows)]
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows_core::w;

fn line(e: &IUIAutomationElement) -> String {
    unsafe {
        let has = |p| e.GetCurrentPattern(p).is_ok_and(|_| true);
        let mut patterns = vec![];
        for (n, p) in [("value", UIA_ValuePatternId), ("text", UIA_TextPatternId), ("toggle", UIA_TogglePatternId), ("invoke", UIA_InvokePatternId), ("expand", UIA_ExpandCollapsePatternId), ("select", UIA_SelectionItemPatternId), ("scroll", UIA_ScrollPatternId)] { if has(p) { patterns.push(n) } }
        format!("{} \"{}\" {}", e.CurrentControlType().map(|t| t.0).unwrap_or(0), String::from_utf16_lossy(&e.CurrentName().unwrap_or_default()), patterns.join(","))
    }
}
fn walk(w: &IUIAutomationTreeWalker, e: &IUIAutomationElement, depth: usize) {
    let mut next = unsafe { w.GetFirstChildElement(e) };
    let mut n = 0;
    while let Ok(c) = next {
        n += 1;
        if n > 600 { return println!("ENDLESS"); }
        println!("{}{}", "  ".repeat(depth), line(&c));
        if depth < 4 { walk(w, &c, depth + 1); }
        next = unsafe { w.GetNextSiblingElement(&c) };
    }
}
fn main() -> windows_core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        if let Some(name) = std::env::args().nth(1).filter(|a| a != "focus") {
            let top = a.ElementFromHandle(FindWindowW(w!("NgoSenSpike"), None)?)?;
            let field = a.CreateAndCondition(&a.CreatePropertyCondition(UIA_NamePropertyId, &windows_core::BSTR::from(name.as_str()).into())?, &a.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_EditControlTypeId.0.into())?)?;
            println!("set {:?}", top.FindFirst(TreeScope_Descendants, &field)?.SetFocus());
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        if std::env::args().nth(1).is_some() { println!("focus {}", line(&a.GetFocusedElement()?)); return Ok(()); }
        let h = FindWindowW(w!("NgoSenSpike"), None)?;
        walk(&a.ControlViewWalker()?, &a.ElementFromHandle(h)?, 0);
    }
    Ok(())
}
