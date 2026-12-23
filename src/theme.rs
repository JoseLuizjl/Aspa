use eframe::egui::{Color32, Context, Theme, Ui};
use std::{fs, path::Path};

pub struct Palette {
    pub surface: Color32,
    pub page: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub teal: Color32,
    pub green: Color32,
    pub line: Color32,
    pub tint: Color32,
    pub red: Color32,
    pub selection: Color32,
    pub disabled: Color32,
    pub pressed: Color32,
    pub danger_bg: Color32,
    pub selected_hover: Color32,
    pub selected: Color32,
    pub translation_bg: Color32,
    pub placeholder: Color32,
    pub translation_hint: Color32,
    pub translation: Color32,
    pub danger_text: Color32,
    pub brand: Color32,
}

pub const LIGHT: Palette = Palette {
    surface: Color32::from_rgb(255, 255, 255),
    page: Color32::from_rgb(243, 246, 247),
    ink: Color32::from_rgb(22, 53, 69),
    muted: Color32::from_rgb(78, 105, 119),
    teal: Color32::from_rgb(0, 121, 104),
    green: Color32::from_rgb(0, 167, 138),
    line: Color32::from_rgb(218, 229, 233),
    tint: Color32::from_rgb(220, 241, 236),
    red: Color32::from_rgb(198, 64, 62),
    selection: Color32::from_rgb(177, 230, 219),
    disabled: Color32::from_rgb(123, 184, 175),
    pressed: Color32::from_rgb(0, 98, 86),
    danger_bg: Color32::from_rgb(255, 236, 234),
    selected_hover: Color32::from_rgb(184, 229, 219),
    selected: Color32::from_rgb(202, 237, 229),
    translation_bg: Color32::from_rgb(231, 246, 241),
    placeholder: Color32::from_rgb(100, 125, 139),
    translation_hint: Color32::from_rgb(74, 120, 112),
    translation: Color32::from_rgb(0, 94, 81),
    danger_text: Color32::from_rgb(155, 48, 44),
    brand: Color32::from_rgb(16, 68, 87),
};

pub const DARK: Palette = Palette {
    surface: Color32::from_rgb(28, 40, 50),
    page: Color32::from_rgb(17, 25, 33),
    ink: Color32::from_rgb(238, 245, 250),
    muted: Color32::from_rgb(175, 195, 206),
    teal: Color32::from_rgb(98, 222, 191),
    green: Color32::from_rgb(66, 205, 173),
    line: Color32::from_rgb(57, 77, 90),
    tint: Color32::from_rgb(32, 63, 64),
    red: Color32::from_rgb(255, 146, 141),
    selection: Color32::from_rgb(39, 90, 85),
    disabled: Color32::from_rgb(89, 137, 132),
    pressed: Color32::from_rgb(136, 239, 213),
    danger_bg: Color32::from_rgb(75, 44, 50),
    selected_hover: Color32::from_rgb(43, 96, 91),
    selected: Color32::from_rgb(35, 79, 76),
    translation_bg: Color32::from_rgb(22, 47, 50),
    placeholder: Color32::from_rgb(153, 177, 192),
    translation_hint: Color32::from_rgb(147, 190, 182),
    translation: Color32::from_rgb(150, 239, 218),
    danger_text: Color32::from_rgb(255, 172, 166),
    brand: Color32::from_rgb(171, 222, 223),
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

pub fn colors(ui: &Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

pub fn restore(ctx: &Context, path: &Path) {
    let dark = fs::read_to_string(path).is_ok_and(|value| value.trim() == "dark");
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
}

pub fn save(path: &Path, dark: bool) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, if dark { "dark" } else { "light" })
}
