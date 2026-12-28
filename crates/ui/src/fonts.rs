//! Text is written with the computer's own fonts. Whatever they lack is looked for in all of its other fonts, and
//! emoji come from the system's own colour font.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use egui::epaint::text::{
    Blob, FallbackRequest, FontInsert, FontProvider, FontTweak, GlyphBitmap, GlyphRasterizer, RasterizedGlyph,
    VariationCoords, has_emoji_presentation,
};
use egui::{FontData, FontDefinitions, FontFamily, FontPriority};
use memmap2::Mmap;

use crate::pics;
use crate::skin::Weight;

/// A font file, and the part of its full name that tells the right face in a collection from the others.
type Face = (&'static str, &'static str);

struct Fonts {
    folders: Vec<PathBuf>,
    open: Mutex<HashMap<PathBuf, Option<Arc<Mmap>>>>,
}

#[cfg(windows)]
mod system {
    use super::{Face, PathBuf, Weight};

    pub fn folders() -> Vec<PathBuf> {
        let windows = std::env::var_os("WINDIR").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
        let own = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Microsoft\Windows\Fonts"));
        [Some(windows.join("Fonts")), own].into_iter().flatten().collect()
    }
    pub fn first(w: Weight) -> &'static [Face] {
        match w {
            Weight::Regular => &[("segoeui.ttf", "")],
            Weight::Semi => &[("seguisb.ttf", ""), ("segoeuib.ttf", "")],
            Weight::Bold => &[("segoeuib.ttf", "")],
            Weight::Black => &[("seguibl.ttf", ""), ("segoeuib.ttf", "")],
        }
    }
    /// The same ones that Windows itself uses in these languages.
    pub fn own(code: &str, bold: bool) -> &'static [Face] {
        match (code, bold) {
            ("ja", false) => {
                &[("YuGothM.ttc", "Yu Gothic UI Regular"), ("meiryo.ttc", "Meiryo UI"), ("msgothic.ttc", "")]
            }
            ("ja", true) => {
                &[("YuGothB.ttc", "Yu Gothic UI Bold"), ("meiryob.ttc", "Meiryo UI Bold"), ("msgothic.ttc", "")]
            }
            ("zh-Hant", false) => &[("msjh.ttc", "Microsoft JhengHei UI")],
            ("zh-Hant", true) => &[("msjhbd.ttc", "Microsoft JhengHei UI Bold")],
            ("zh", false) => &[("msyh.ttc", "Microsoft YaHei UI"), ("simsun.ttc", "")],
            ("zh", true) => &[("msyhbd.ttc", "Microsoft YaHei UI Bold"), ("simhei.ttf", ""), ("simsun.ttc", "")],
            ("ko", false) => &[("malgun.ttf", "")],
            ("ko", true) => &[("malgunbd.ttf", "")],
            _ => &[],
        }
    }
    pub const OTHERS: &[&str] =
        &["Nirmala.ttc", "Nirmala.ttf", "LeelawUI.ttf", "ebrima.ttf", "gadugi.ttf", "seguisym.ttf"];
}

#[cfg(target_os = "macos")]
mod system {
    use super::{Face, PathBuf, Weight};

    pub fn folders() -> Vec<PathBuf> {
        let own = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Fonts"));
        let ours = ["/System/Library/Fonts", "/System/Library/Fonts/Supplemental", "/Library/Fonts"];
        ours.into_iter().map(PathBuf::from).chain(own).collect()
    }
    pub fn first(w: Weight) -> &'static [Face] {
        match w {
            Weight::Black => &[("SFNSRounded.ttf", ""), ("SFNS.ttf", ""), ("HelveticaNeue.ttc", "Helvetica Neue Bold")],
            Weight::Regular => &[("SFNS.ttf", ""), ("HelveticaNeue.ttc", "Helvetica Neue")],
            _ => &[("SFNS.ttf", ""), ("HelveticaNeue.ttc", "Helvetica Neue Bold")],
        }
    }
    pub fn own(code: &str, bold: bool) -> &'static [Face] {
        match (code, bold) {
            ("ja", false) => &[("ヒラギノ角ゴシック W3.ttc", ""), ("Hiragino Sans GB.ttc", "")],
            ("ja", true) => &[("ヒラギノ角ゴシック W6.ttc", ""), ("ヒラギノ角ゴシック W3.ttc", "")],
            ("zh-Hant" | "zh", false) => {
                &[("PingFang.ttc", ""), ("Hiragino Sans GB.ttc", "W3"), ("STHeiti Light.ttc", "")]
            }
            ("zh-Hant" | "zh", true) => {
                &[("PingFang.ttc", "Semibold"), ("Hiragino Sans GB.ttc", "W6"), ("STHeiti Medium.ttc", "")]
            }
            ("ko", false) => &[("AppleSDGothicNeo.ttc", "Regular")],
            ("ko", true) => &[("AppleSDGothicNeo.ttc", "Bold")],
            _ => &[],
        }
    }
    pub const OTHERS: &[&str] =
        &["Apple Symbols.ttf", "Thonburi.ttc", "Kohinoor.ttc", "GeezaPro.ttc", "Arial Unicode.ttf"];
}

/// Only for trying the settings on a computer that has no app.
#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    use super::{Face, PathBuf, Weight};

    pub fn folders() -> Vec<PathBuf> {
        let folders = ["opentype/inter", "truetype/dejavu", "opentype/ipafont-gothic", "truetype/liberation"];
        let more = ["opentype/noto", "truetype/wqy", "truetype/noto"];
        folders.into_iter().chain(more).map(|f| PathBuf::from("/usr/share/fonts").join(f)).collect()
    }
    pub fn first(w: Weight) -> &'static [Face] {
        match w {
            Weight::Regular => &[("Inter-Regular.otf", ""), ("DejaVuSans.ttf", "")],
            Weight::Semi => &[("Inter-SemiBold.otf", ""), ("DejaVuSans-Bold.ttf", "")],
            Weight::Bold => &[("Inter-Bold.otf", ""), ("DejaVuSans-Bold.ttf", "")],
            Weight::Black => &[("Inter-Black.otf", ""), ("DejaVuSans-Bold.ttf", "")],
        }
    }
    pub fn own(_: &str, _: bool) -> &'static [Face] {
        &[("ipagp.ttf", ""), ("wqy-zenhei.ttc", "")]
    }
    pub const OTHERS: &[&str] = &["DejaVuSans.ttf"];
}

/// Which script's fonts come first: "ja", "zh", "zh-Hant", "ko", or nothing in particular.
fn script(code: &str) -> &'static str {
    let code = code.to_lowercase();
    let is = |s: &str| code == s || code.starts_with(&format!("{s}-"));
    if is("zh-hant") || is("zh-tw") || is("zh-hk") {
        "zh-Hant"
    } else if is("zh") {
        "zh"
    } else if is("ja") {
        "ja"
    } else if is("ko") {
        "ko"
    } else {
        ""
    }
}

/// Reads the name that `skin::font` gave.
fn read(family: &FontFamily) -> (Weight, &str) {
    let FontFamily::Name(name) = family else { return (Weight::Regular, "") };
    let (weight, code) = name.split_once(' ').unwrap_or((name, ""));
    (Weight::ALL.into_iter().find(|w| w.name() == weight).unwrap_or(Weight::Regular), code)
}

impl Fonts {
    /// The file, without reading it: only the parts that are used get loaded.
    fn file(&self, path: &Path) -> Option<Arc<Mmap>> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let map = |p: &Path| {
            let file = File::open(p).ok()?;
            // SAFETY: a font that is in use is never written to, on neither system.
            unsafe { Mmap::map(&file) }.ok().map(Arc::new)
        };
        open.entry(path.to_owned()).or_insert_with(|| map(path)).clone()
    }
    fn find(&self, name: &str) -> Option<(PathBuf, Arc<Mmap>)> {
        self.folders.iter().map(|f| f.join(name)).find_map(|p| Some((p.clone(), self.file(&p)?)))
    }
    fn insert(path: &Path, index: u32, data: &Arc<Mmap>, w: Weight) -> FontInsert {
        // The Mac's own font has every weight in one file.
        let one = ttf_parser::Face::parse(data, index).is_ok_and(|f| f.is_variable());
        let coords = if one { VariationCoords::new([(b"wght", w.wght())]) } else { VariationCoords::default() };
        let blob: Blob = Arc::new(Shared(data.clone()));
        let data = FontData::from_blob(blob, index).tweak(FontTweak { coords, ..FontTweak::default() });
        let name = format!("{} {index} {}", path.display(), if one { w.name() } else { "" });
        FontInsert::new(&name, data, Vec::new())
    }
    fn face(&self, (file, name): Face, w: Weight) -> Option<FontInsert> {
        let (path, data) = self.find(file)?;
        let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
        let named = |i: &u32| full_name(&data, *i).is_some_and(|n| n == name || n.ends_with(&format!(" {name}")));
        let index = if name.is_empty() { 0 } else { (0..count).find(named).unwrap_or(0) };
        ttf_parser::Face::parse(&data, index).ok()?;
        Some(Self::insert(&path, index, &data, w))
    }
}

struct Shared(Arc<Mmap>);
impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

fn full_name(data: &[u8], index: u32) -> Option<String> {
    let face = ttf_parser::Face::parse(data, index).ok()?;
    let names = face.names().into_iter().filter(|n| n.name_id == ttf_parser::name_id::FULL_NAME);
    names.filter_map(|n| n.to_string()).find(|n| n.is_ascii())
}

impl FontProvider for Fonts {
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        let (w, code) = read(family);
        let faces = system::first(w).iter().chain(system::own(script(code), w != Weight::Regular));
        // One good font to start with, and all of those for the language.
        faces.filter_map(|f| self.face(*f, w)).collect()
    }

    fn font_for(&self, wanted: &FallbackRequest<'_>) -> Option<FontInsert> {
        let first = wanted.cluster.chars().next()?;
        if has_emoji_presentation(wanted.cluster) {
            return None; // `emoji` below does it better.
        }
        let (w, _) = read(wanted.family);
        let has = |data: &Mmap, i: u32| {
            ttf_parser::Face::parse(data, i).is_ok_and(|f| f.glyph_index(first).is_some_and(|g| g.0 > 0))
        };
        let known = ["zh", "ja", "ko", "zh-Hant"].into_iter().flat_map(|s| system::own(s, w != Weight::Regular));
        for face in known {
            if let Some(f) = self.face(*face, w)
                && ttf_parser::Face::parse(f.data.bytes(), f.data.index).is_ok_and(|f| f.glyph_index(first).is_some())
            {
                return Some(f);
            }
        }
        let others = system::OTHERS.iter().filter_map(|n| self.find(n).map(|(p, _)| p));
        let all = self.folders.iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten().map(|f| f.path());
        let font = |p: &PathBuf| {
            p.extension().is_some_and(|e| ["ttf", "ttc", "otf"].iter().any(|x| e.eq_ignore_ascii_case(x)))
        };
        let rest = others.chain(all.filter(font));
        rest.into_iter().find_map(|path| {
            let data = self.file(&path)?;
            let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
            (0..count).find(|i| has(&data, *i)).map(|i| Self::insert(&path, i, &data, w))
        })
    }
}

/// Emoji in colour, drawn by the system.
fn emoji() -> GlyphRasterizer {
    GlyphRasterizer::new("cat emoji", |wanted| {
        if !has_emoji_presentation(wanted.cluster) {
            return None;
        }
        let side = (wanted.font_size_px * 1.25).ceil();
        let p = cat_art::sticker::emoji(wanted.cluster, side as u32, wanted.font_size_px * 1.05);
        let offset_px = egui::vec2(0.0, -wanted.font_size_px * 1.02);
        let bitmap = GlyphBitmap { image: pics::texture(&p), offset_px, is_color: true };
        Some(RasterizedGlyph { bitmap, advance_px: side })
    })
}

/// Teaches egui our fonts. Call it once, before the first frame.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(FontDefinitions::empty());
    ctx.add_font_provider(Arc::new(Fonts { folders: system::folders(), open: Mutex::default() }));
    ctx.add_glyph_rasterizer(emoji().with_priority(FontPriority::Highest));
}
