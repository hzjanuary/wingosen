//! The window's colours, 0xRRGGBB. High contrast uses the system's instead (ui::contrast).

#[derive(Clone, Copy)]
pub struct Colors {
    pub dark: bool,
    pub pane: u32,
    pub pane_ink: u32,
    pub pane_on: u32,
    pub pane_on_ink: u32,
    pub pane_soft: u32,
    pub paper: u32,
    pub ink: u32,
    pub soft: u32,
    pub hair: u32,
    pub edge: u32,
    pub field: u32,
    pub tint: u32,
    pub accent: u32,
    pub on: u32,
    pub on_ink: u32,
    pub act: u32,
    pub act_ink: u32,
    pub bad: u32,
    /// A button's fill and outline, so that it does not look like a field.
    pub btn: u32,
    pub btn_edge: u32,
    /// What cannot be used now: its text and outline, its fill, and what lies on that fill.
    pub off: u32,
    pub off_fill: u32,
    pub off_ink: u32,
}

pub const LIGHT: Colors = Colors {
    dark: false,
    pane: 0x1c6b5f,
    pane_ink: 0xffffff,
    pane_on: 0x125247,
    pane_on_ink: 0xffffff,
    pane_soft: 0xd8ebe5,
    paper: 0xffffff,
    ink: 0x17211f,
    soft: 0x50605c,
    hair: 0xdde5e2,
    edge: 0x75857f,
    field: 0xffffff,
    tint: 0xe6f1ed,
    accent: 0x1c6b5f,
    on: 0x1c6b5f,
    on_ink: 0xffffff,
    act: 0x1c6b5f,
    act_ink: 0xffffff,
    bad: 0xb3261e,
    btn: 0xedf2f0,
    btn_edge: 0xc3cfca,
    off: 0x75857f,
    off_fill: 0xdde5e2,
    off_ink: 0x75857f,
};

pub const DARK: Colors = Colors {
    dark: true,
    pane: 0x0f3a33,
    pane_ink: 0xffffff,
    pane_on: 0x1d5a4f,
    pane_on_ink: 0xffffff,
    pane_soft: 0xb9d6ce,
    paper: 0x131a18,
    ink: 0xe9f0ed,
    soft: 0xa3b3ae,
    hair: 0x2a3733,
    edge: 0x6b7f79,
    field: 0x1b2421,
    tint: 0x18302a,
    accent: 0x6fcbb8,
    on: 0x2f8f7e,
    on_ink: 0xffffff,
    act: 0x247b6c,
    act_ink: 0xffffff,
    bad: 0xf2a09a,
    btn: 0x222e2a,
    btn_edge: 0x3d4d48,
    off: 0x6b7f79,
    off_fill: 0x2a3733,
    off_ink: 0x6b7f79,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast of two colours.
    fn contrast(a: u32, b: u32) -> f64 {
        let light = |c: u32| {
            let part = |s: u32| {
                let v = (c >> s & 0xff) as f64 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn the_measure_itself() {
        assert!((contrast(0, 0xffffff) - 21.0).abs() < 0.01);
        assert!((contrast(0x777777, 0xffffff) - 4.48).abs() < 0.01);
    }

    #[test]
    fn text_reads_and_controls_show_in_both_looks() {
        for k in [LIGHT, DARK] {
            let text = [
                (k.ink, k.paper),
                (k.ink, k.tint),
                (k.ink, k.field),
                (k.soft, k.paper),
                (k.soft, k.tint),
                (k.soft, k.field),
                (k.accent, k.paper),
                (k.accent, k.tint),
                (k.bad, k.paper),
                (k.ink, k.btn),
                (k.bad, k.btn),
                (k.bad, k.tint),
                (k.pane_ink, k.pane),
                (k.pane_soft, k.pane),
                (k.pane_on_ink, k.pane_on),
                (k.act_ink, k.act),
                (k.act_ink, k.pane_on),
            ];
            for (n, (a, b)) in text.into_iter().enumerate() {
                assert!(contrast(a, b) >= 4.5, "text {n} dark={}: {:.2}", k.dark, contrast(a, b));
            }
            let shapes = [
                (k.edge, k.paper),
                (k.edge, k.field),
                (k.edge, k.tint),
                (k.on, k.paper),
                (k.on, k.tint),
                (k.on_ink, k.on),
                (k.accent, k.field),
                (k.pane_ink, k.pane),
            ];
            for (n, (a, b)) in shapes.into_iter().enumerate() {
                assert!(contrast(a, b) >= 3.0, "shape {n} dark={}: {:.2}", k.dark, contrast(a, b));
            }
        }
    }
}
