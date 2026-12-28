//! CoreText, CoreGraphics and ImageIO.

use std::ffi::c_void;
use std::path::Path;
use std::ptr::{NonNull, null};

use objc2_core_foundation::{
    CFAttributedString, CFBoolean, CFDictionary, CFNumber, CFRange, CFRetained, CFString, CFType, CFURL, CGFloat,
    CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGGlyph, CGImage, CGImageAlphaInfo, CGPath, CGPathElement,
    CGPathElementType, kCGColorSpaceSRGB,
};
use objc2_core_text::{
    CTFont, CTFontDescriptor, CTFontUIFontType, CTLine, CTRun, kCTFontAttributeName, kCTFontTraitsAttribute,
    kCTFontWeightTrait, kCTLanguageAttributeName,
};
use objc2_image_io::{
    CGImageSource, kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform,
    kCGImageSourceThumbnailMaxPixelSize,
};
use tiny_skia::{IntSize, PathBuilder, Pixmap};

use crate::canvas::{Shape, blank};
use crate::text::SIZE;

fn line(s: &str, code: &str, font: &CTFont) -> CFRetained<CTLine> {
    let code = CFString::from_str(code);
    // SAFETY: both names are constants of CoreText.
    let (font_name, language) = unsafe { (kCTFontAttributeName, kCTLanguageAttributeName) };
    let how = CFDictionary::<CFString, CFType>::from_slices(&[font_name, language], &[font, &code]);
    let text = CFString::from_str(s);
    // SAFETY: the dictionary holds what CoreText expects for these names.
    unsafe {
        let text = CFAttributedString::new(None, Some(&text), Some(how.as_opaque())).expect("a short text");
        CTLine::with_attributed_string(&text)
    }
}

/// The hand-written font has no Chinese, Japanese or Korean, and what macOS puts in its place is thin. The heavy system
/// font suits a shout better.
fn font(s: &str) -> CFRetained<CTFont> {
    let far = s.chars().any(|c| (0x2E80..0x10000).contains(&(c as u32)));
    let size = CGFloat::from(SIZE);
    if !far {
        let name = CFString::from_static_str("ChalkboardSE-Bold");
        // SAFETY: no matrix is allowed. A name that isn't there gives another font, so it is compared.
        let font = unsafe { CTFont::with_name(&name, size, null()) };
        // SAFETY: a plain question.
        if unsafe { font.post_script_name() }.to_string() == "ChalkboardSE-Bold" {
            return font;
        }
    }
    // SAFETY: the attributes are the ones that CoreText describes: a weight inside of the traits.
    unsafe {
        let plain = CTFont::new_ui_font_for_language(CTFontUIFontType::System, size, None).expect("the system font");
        let heavy = CFNumber::new_f64(0.62);
        let traits = CFDictionary::<CFString, CFType>::from_slices(&[kCTFontWeightTrait], &[&heavy]);
        let how = CFDictionary::<CFString, CFType>::from_slices(&[kCTFontTraitsAttribute], &[traits.as_opaque()]);
        let how = CTFontDescriptor::with_attributes(how.as_opaque());
        plain.copy_with_attributes(size, null(), Some(&how))
    }
}

struct Pen {
    to: PathBuilder,
    x: f32,
    y: f32,
}
unsafe extern "C-unwind" fn piece(pen: *mut c_void, e: NonNull<CGPathElement>) {
    // SAFETY: CGPathApply passes on our own pen, and as many points as the kind of piece needs.
    let (pen, kind, points) = unsafe { (&mut *pen.cast::<Pen>(), e.as_ref().r#type, e.as_ref().points) };
    let at = |i: usize| {
        // SAFETY: as above.
        let p = unsafe { points.add(i).read() };
        (pen.x + p.x as f32, pen.y - p.y as f32)
    };
    match kind {
        CGPathElementType::MoveToPoint => {
            let a = at(0);
            pen.to.move_to(a.0, a.1);
        }
        CGPathElementType::AddLineToPoint => {
            let a = at(0);
            pen.to.line_to(a.0, a.1);
        }
        CGPathElementType::AddQuadCurveToPoint => {
            let (a, b) = (at(0), at(1));
            pen.to.quad_to(a.0, a.1, b.0, b.1);
        }
        CGPathElementType::AddCurveToPoint => {
            let (a, b, c) = (at(0), at(1), at(2));
            pen.to.cubic_to(a.0, a.1, b.0, b.1, c.0, c.1);
        }
        _ => pen.to.close(),
    }
}

pub(crate) fn outline(s: &str, code: &str) -> Shape {
    let line = line(s, code, &font(s));
    let mut pen = Pen { to: PathBuilder::new(), x: 0.0, y: 0.0 };
    // SAFETY: the buffers are as long as the number of glyphs, and a line only holds runs, each with its own font.
    unsafe {
        let runs = line.glyph_runs();
        for i in 0..runs.count() {
            let run = &*runs.value_at_index(i).cast::<CTRun>();
            let n = run.glyph_count() as usize;
            if n == 0 {
                continue;
            }
            let (mut glyphs, mut places) = (vec![CGGlyph::default(); n], vec![CGPoint::ZERO; n]);
            let all = CFRange { location: 0, length: 0 };
            run.glyphs(all, NonNull::from(&mut glyphs[..]).cast());
            run.positions(all, NonNull::from(&mut places[..]).cast());
            let name: *const CFString = kCTFontAttributeName;
            let font = run.attributes().value(name.cast()).cast::<CTFont>();
            let Some(font) = font.as_ref() else { continue };
            for (glyph, p) in glyphs.into_iter().zip(places) {
                (pen.x, pen.y) = (p.x as f32, -p.y as f32);
                if let Some(path) = font.path_for_glyph(glyph, null()) {
                    CGPath::apply(Some(&path), (&raw mut pen).cast(), Some(piece));
                }
            }
        }
    }
    Shape(pen.to.finish())
}

/// Lets CoreGraphics draw into a pixmap.
fn drawn(w: u32, h: u32, draw: impl FnOnce(&CGContext)) -> Option<Pixmap> {
    let mut data = vec![0u8; w as usize * h as usize * 4];
    // SAFETY: the context only lives inside of this block, and the buffer is as large as it is told.
    unsafe {
        let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB));
        let (to, row) = (data.as_mut_ptr().cast(), w as usize * 4);
        let how = CGImageAlphaInfo::PremultipliedLast.0;
        let c = CGBitmapContextCreate(to, w as usize, h as usize, 8, row, space.as_deref(), how)?;
        draw(&c);
    }
    Pixmap::from_vec(data, IntSize::from_wh(w, h)?)
}

pub(crate) fn emoji(s: &str, n: u32, size: f32) -> Pixmap {
    // SAFETY: a plain question.
    let font = unsafe { CTFont::new_ui_font_for_language(CTFontUIFontType::System, size.into(), None) };
    let line = line(s, "en", &font.expect("the system font"));
    let middle = f64::from(n) / 2.0;
    let made = drawn(n, n, |c| {
        let (mut up, mut down, mut gap) = (0.0, 0.0, 0.0);
        // SAFETY: there is room for the three numbers.
        let w = unsafe { line.typographic_bounds(&mut up, &mut down, &mut gap) };
        CGContext::set_text_position(Some(c), middle - w / 2.0, middle - (up + down) / 2.0 + down);
        // SAFETY: a plain call.
        unsafe { line.draw(c) };
    });
    made.unwrap_or_else(|| blank(n, n))
}

pub(crate) fn picture(file: &Path) -> Option<Pixmap> {
    let url = CFURL::from_file_path(file)?;
    // SAFETY: the options are the ones that ImageIO describes. A photo is far larger than a sticker ever is.
    let image = unsafe {
        let source = CGImageSource::with_url(&url, None)?;
        let (always, turned, largest) = (
            kCGImageSourceCreateThumbnailFromImageAlways,
            kCGImageSourceCreateThumbnailWithTransform,
            kCGImageSourceThumbnailMaxPixelSize,
        );
        let (yes, size) = (CFBoolean::new(true), CFNumber::new_i32(1200));
        let how = CFDictionary::<CFString, CFType>::from_slices(&[always, turned, largest], &[yes, yes, &size]);
        source.thumbnail_at_index(0, Some(how.as_opaque()))?
    };
    let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    drawn(w as u32, h as u32, |c| {
        let all = CGRect { origin: CGPoint::ZERO, size: CGSize { width: w as f64, height: h as f64 } };
        CGContext::draw_image(Some(c), all, Some(&image));
    })
}
