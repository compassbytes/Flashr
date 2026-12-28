//! Het uiterlijk van het menu met Secure Boot aan. De ondertekende GRUB weigert eigen lettertypes, maar plaatjes mogen wel.
//! Daarom staat elke regel als plaatje (icoon + naam) klaar en staan de vaste teksten in de achtergrond.

use crate::builder::Look;
use image::{imageops, Rgba, RgbaImage};
use std::path::Path;

/// Breedte en hoogte van een regel; de hoogte is die van de iconen.
const WIDE: u32 = 620;
const HIGH: u32 = 52;
const TEXT_AT: u32 = 74;

/// Lettertype van GRUB (pf2): dezelfde letters als in het gewone bootmenu.
struct Font { b: &'static [u8], chars: Vec<(u32, usize)>, up: i32, down: i32 }

struct Glyph { w: usize, h: usize, x: i32, y: i32, next: i32, bits: usize }

impl Font {
    fn open(b: &'static [u8]) -> Option<Font> {
        let u16b = |o: usize| Some(u16::from_be_bytes(b.get(o..o + 2)?.try_into().ok()?));
        let u32b = |o: usize| Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?));
        let mut f = Font { b, chars: vec![], up: 0, down: 0 };
        let mut at = 0;
        while let Some(kind) = b.get(at..at + 4) {
            let len = u32b(at + 4)? as usize;
            let d = at + 8;
            match kind {
                b"ASCE" => f.up = u16b(d)? as i32,
                b"DESC" => f.down = u16b(d)? as i32,
                b"CHIX" => for i in 0..len / 9 { f.chars.push((u32b(d + i * 9)?, u32b(d + i * 9 + 5)? as usize)); },
                b"DATA" => break,
                _ => {}
            }
            at = d + len;
        }
        (!f.chars.is_empty()).then_some(f)
    }
    fn glyph(&self, c: char) -> Option<Glyph> {
        let find = |c: char| self.chars.binary_search_by_key(&(c as u32), |x| x.0).ok();
        let at = self.chars[find(c).or_else(|| find('?'))?].1;
        let n = |o: usize| self.b.get(at + o..at + o + 2).map(|b| i16::from_be_bytes([b[0], b[1]]) as i32);
        Some(Glyph { w: n(0)? as usize, h: n(2)? as usize, x: n(4)?, y: n(6)?, next: n(8)?, bits: at + 10 })
    }
    fn width(&self, t: &str) -> i32 { t.chars().filter_map(|c| self.glyph(c)).map(|g| g.next).sum() }
    /// `mid`: de hoogte waar het midden van de tekst komt.
    fn draw(&self, to: &mut RgbaImage, mut x: i32, mid: i32, t: &str, color: Rgba<u8>) {
        let base = mid + (self.up - self.down) / 2;
        for g in t.chars().filter_map(|c| self.glyph(c)) {
            for i in 0..g.w * g.h {
                if self.b.get(g.bits + i / 8).is_none_or(|b| b & (0x80 >> (i % 8)) == 0) { continue; }
                let (px, py) = (x + g.x + (i % g.w) as i32, base - g.y - g.h as i32 + (i / g.w) as i32);
                if px >= 0 && py >= 0 && (px as u32) < to.width() && (py as u32) < to.height() { to.put_pixel(px as u32, py as u32, color); }
            }
            x += g.next;
        }
    }
    fn fit(&self, t: &str, max: i32) -> String {
        if self.width(t) <= max { return t.into(); }
        let mut s: Vec<char> = t.chars().collect();
        while !s.is_empty() && self.width(&format!("{}...", s.iter().collect::<String>().trim_end())) > max { s.pop(); }
        format!("{}...", s.iter().collect::<String>().trim_end())
    }
}

fn color(hex: &str) -> Rgba<u8> {
    let n = u32::from_str_radix(hex.trim_matches(['"', '#', ' ']), 16).unwrap_or(0);
    Rgba([(n >> 16) as u8, (n >> 8) as u8, n as u8, 255])
}

/// Kleur van het label met deze tekst in theme.txt.
fn label_color(theme: &str, text: &str) -> Option<Rgba<u8>> {
    let l = theme.lines().find(|l| l.contains(text))?;
    Some(color(l.split("color = \"").nth(1)?.split('"').next()?))
}

fn save(i: &RgbaImage, to: &Path) -> Result<(), String> {
    let mut o = std::io::Cursor::new(vec![]);
    i.write_to(&mut o, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    std::fs::write(to, o.into_inner()).map_err(|e| format!("The start menu for Secure Boot could not be written: {e}"))
}

/// `rows`: (icoon, naam), in de volgorde van het menu. De plaatjes heten r0, r1, ...
pub fn write(look: &Look, out: &Path, rows: &[(String, String)]) -> Result<(), String> {
    let miss = |n: &str| format!("The boot menu look is not complete ({n})");
    let theme = String::from_utf8_lossy(look.file("theme.txt").ok_or_else(|| miss("theme.txt"))?).to_string();
    let font = |n: &str| look.file(n).and_then(Font::open).ok_or_else(|| miss(n));
    let (bold, plain, small) = (font("inter-semibold-24.pf2")?, font("inter-regular-24.pf2")?, font("inter-regular-18.pf2")?);
    let ink = theme.lines().find_map(|l| l.trim().strip_prefix("item_color =")).map(color).ok_or_else(|| miss("item_color"))?;
    let icons = out.join("icons");
    let _ = std::fs::remove_dir_all(&icons);
    std::fs::create_dir_all(&icons).map_err(|e| e.to_string())?;
    for (n, (icon, name)) in rows.iter().enumerate() {
        let mut im = RgbaImage::new(WIDE, HIGH);
        let i = look.file(&format!("icons/{icon}.png")).or_else(|| look.file("icons/flashr-own.png")).ok_or_else(|| miss(icon))?;
        let i = image::load_from_memory(i).map_err(|e| e.to_string())?.to_rgba8();
        imageops::replace(&mut im, &i, 0, 0);
        bold.draw(&mut im, TEXT_AT as i32, HIGH as i32 / 2, &bold.fit(name, (WIDE - TEXT_AT) as i32), ink);
        save(&im, &icons.join(format!("r{n}.png")))?;
    }

    let bg = match look.background(false) { Some(b) => b?, None => look.file("background.png").ok_or_else(|| miss("background"))?.to_vec() };
    let mut bg = image::load_from_memory(&bg).map_err(|e| e.to_string())?.to_rgba8();
    let (w, h) = (bg.width() as i32, bg.height() as i32);
    let green = label_color(&theme, "@FLASHR_VERSION@").unwrap_or(ink);
    let mute = label_color(&theme, "@VTOY_HOTKEY_TIP@").unwrap_or(ink);
    small.draw(&mut bg, w * 83 / 100, h * 8 / 100 + 15, concat!("Flashr ", env!("CARGO_PKG_VERSION")), green);
    plain.draw(&mut bg, w * 28 / 100 + 10, h * 87 / 100 + 26, "Enter: start    Secure Boot is on: only prepared systems are listed", mute);
    let mut o = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgba8(bg).to_rgb8().write_to(&mut o, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    std::fs::write(out.join("background.png"), o.into_inner()).map_err(|e| format!("The start menu for Secure Boot could not be written: {e}"))?;

    // De tekst in een plaatje verandert niet van kleur bij het kiezen. Donkere letters krijgen daarom een lichte keuzebalk.
    let dark = ink.0[..3].iter().map(|c| *c as u32).sum::<u32>() < 3 * 128;
    for side in ["c", "e", "n", "ne", "nw", "s", "se", "sw", "w"] {
        for kind in ["select", "scrollbar_frame", "scrollbar_thumb"] {
            let name = format!("{kind}_{side}.png");
            let Some(f) = look.file(&name) else { continue };
            if kind != "select" || !dark { std::fs::write(out.join(&name), f).map_err(|e| e.to_string())?; continue; }
            let mut i = image::load_from_memory(f).map_err(|e| e.to_string())?.to_rgba8();
            for p in i.pixels_mut() { for c in 0..3 { p.0[c] = (p.0[c] as u32 * 16 / 100 + 255 * 84 / 100) as u8; } }
            save(&i, &out.join(&name))?;
        }
    }

    let mut t = String::new();
    for l in theme.split("# Keys").next().unwrap_or_default().lines() {
        let key = l.trim().split(' ').next().unwrap_or_default();
        let new = match key {
            k if k.starts_with("terminal-") => continue,
            "item_font" | "selected_item_font" => format!("    {key} = \"Unifont Regular 16\""),
            "icon_width" => format!("    icon_width = {WIDE}"),
            "item_icon_space" => "    item_icon_space = 0".into(),
            // De naam zelf is onzichtbaar, die staat in het plaatje
            "item_color" | "selected_item_color" => format!("    {key} = \"#FFFFFF00\""),
            _ => l.to_string(),
        };
        t += &new;
        t.push('\n');
    }
    std::fs::write(out.join("theme.txt"), t).map_err(|e| e.to_string())
}
