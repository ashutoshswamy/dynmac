//! Drawing helpers shared by everything on the island.

use objc2::{AnyThread, rc::Retained, runtime::AnyObject};
use objc2_app_kit::*;
use objc2_foundation::*;

/// The cover's most prominent colour, kept light enough to read on black.
/// None for covers without real colour.
pub fn accent(data: &NSData) -> Option<Retained<NSColor>> {
    let rep = NSBitmapImageRep::imageRepWithData(data)?;
    const GRID: isize = 20;
    // Total weight, weighted hue and weighted saturation for 12 hue ranges.
    let mut bins = [[0.0f64; 3]; 12];
    for i in 0..GRID * GRID {
        let x = (i % GRID) * rep.pixelsWide() / GRID;
        let y = (i / GRID) * rep.pixelsHigh() / GRID;
        let Some(c) = rep.colorAtX_y(x, y) else { continue };
        let Some(c) = c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()) else { continue };
        let (h, s, b) = (c.hueComponent(), c.saturationComponent(), c.brightnessComponent());
        let weight = s * b;
        if s > 0.25 && b > 0.2 {
            let bin = &mut bins[(h * 12.0) as usize % 12];
            bin[0] += weight;
            bin[1] += weight * h;
            bin[2] += weight * s;
        }
    }
    let best = bins.iter().max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
    if best[0] < (GRID * GRID) as f64 * 0.02 {
        return None;
    }
    let (hue, saturation) = (best[1] / best[0], (best[2] / best[0]).min(0.6));
    Some(NSColor::colorWithHue_saturation_brightness_alpha(hue, saturation, 0.95, 1.0))
}

/// Flares into the top edge like the hardware notch, round at the bottom.
pub fn island_path(w: f64, h: f64, ear: f64, radius: f64) -> Retained<NSBezierPath> {
    let r = radius.min(h - ear);
    // Short handles leave the corners slightly squarer than a circle.
    let (e, k) = (ear * 0.45, r * 0.40);
    let p = NSPoint::new;
    let path = NSBezierPath::bezierPath();
    path.moveToPoint(p(0.0, 0.0));
    path.curveToPoint_controlPoint1_controlPoint2(p(ear, ear), p(ear - e, 0.0), p(ear, e));
    path.lineToPoint(p(ear, h - r));
    path.curveToPoint_controlPoint1_controlPoint2(p(ear + r, h), p(ear, h - k), p(ear + k, h));
    path.lineToPoint(p(w - ear - r, h));
    path.curveToPoint_controlPoint1_controlPoint2(
        p(w - ear, h - r),
        p(w - ear - k, h),
        p(w - ear, h - k),
    );
    path.lineToPoint(p(w - ear, ear));
    path.curveToPoint_controlPoint1_controlPoint2(p(w, 0.0), p(w - ear, e), p(w - ear + e, 0.0));
    path.closePath();
    path
}

pub fn image(bytes: &[u8]) -> Option<Retained<NSImage>> {
    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))
}

/// A round status symbol: black glyph on a coloured disc.
fn badge(name: &str, label: &str, color: &NSColor, r: NSRect, alpha: f64) {
    let palette = NSArray::from_slice(&[&*gray(0.0, 1.0), color]);
    let color = NSImageSymbolConfiguration::configurationWithPaletteColors(&palette);
    let image = symbol_image(name, label, r.size.height).and_then(|i| {
        let config = i.symbolConfiguration().configurationByApplyingConfiguration(&color);
        i.imageWithSymbolConfiguration(&config)
    });
    if let Some(image) = image {
        draw_image(&image, r, alpha);
    }
}

pub fn draw_check(r: NSRect, alpha: f64) {
    badge("checkmark.circle.fill", "Done", &green(1.0), r, alpha);
}

pub fn draw_alert(r: NSRect, alpha: f64) {
    badge("exclamationmark.circle.fill", "Needs attention", &NSColor::systemOrangeColor(), r, alpha);
}

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub fn gray(white: f64, alpha: f64) -> Retained<NSColor> {
    NSColor::colorWithWhite_alpha(white, alpha)
}

pub fn green(alpha: f64) -> Retained<NSColor> {
    NSColor::systemGreenColor().colorWithAlphaComponent(alpha)
}

pub fn pill(r: NSRect) {
    let radius = r.size.height / 2.0;
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, radius, radius).fill();
}

pub fn symbol_image(name: &str, label: &str, size: f64) -> Option<Retained<NSImage>> {
    let weight = unsafe { NSFontWeightMedium };
    let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(size, weight);
    NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        Some(&NSString::from_str(label)),
    )?
    .imageWithSymbolConfiguration(&config)
}

pub fn draw_image(image: &NSImage, r: NSRect, alpha: f64) {
    unsafe {
        image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
            r,
            NSRect::ZERO,
            NSCompositingOperation::SourceOver,
            alpha,
            true,
            None,
        );
    }
}

pub fn draw_art(image: Option<&NSImage>, logo: Option<&NSImage>, r: NSRect, radius: f64, alpha: f64) {
    let clip = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(r, radius, radius);
    NSGraphicsContext::saveGraphicsState_class();
    if let Some(image) = image {
        clip.addClip();
        draw_image(image, r, alpha);
        // Keeps the edge of dark covers visible. Half the stroke is clipped away.
        gray(1.0, 0.14 * alpha).setStroke();
        clip.setLineWidth(1.0);
        clip.stroke();
    } else {
        gray(0.16, alpha).setFill();
        clip.fill();
        if let Some(logo) = logo {
            let inset = r.size.width * 0.28;
            draw_image(logo, NSInsetRect(r, inset, inset), alpha);
        }
    }
    NSGraphicsContext::restoreGraphicsState_class();
}

/// Returns the width of the drawn text.
pub fn text(s: &str, r: NSRect, size: f64, bold: bool, color: &NSColor, align: NSTextAlignment) -> f64 {
    let weight = unsafe { if bold { NSFontWeightSemibold } else { NSFontWeightRegular } };
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(size, weight);
    let style = NSMutableParagraphStyle::new();
    style.setAlignment(align);
    style.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    let attrs = unsafe {
        NSDictionary::<NSAttributedStringKey, AnyObject>::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName, NSParagraphStyleAttributeName],
            &[font.as_ref(), color.as_ref(), style.as_ref()],
        )
    };
    let s = NSString::from_str(s);
    unsafe {
        s.drawInRect_withAttributes(r, Some(&attrs));
        s.sizeWithAttributes(Some(&attrs)).width.min(r.size.width)
    }
}

/// A bar standing on `r`'s lower edge, rounded only at the top.
pub fn column(r: NSRect) {
    let radius = (r.size.height / 2.0).min(4.0).min(r.size.width / 2.0);
    NSGraphicsContext::saveGraphicsState_class();
    NSBezierPath::bezierPathWithRect(r).addClip();
    let tall = rect(r.origin.x, r.origin.y, r.size.width, r.size.height + radius);
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(tall, radius, radius).fill();
    NSGraphicsContext::restoreGraphicsState_class();
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
