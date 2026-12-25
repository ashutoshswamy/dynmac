//! Bars beside the cover that dance while music plays.

use crate::island::reduce_motion;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSColor, NSView};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNumber, NSObjectNSKeyValueCoding, NSString};
use objc2_quartz_core::{
    CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CATransaction,
    kCAMediaTimingFunctionEaseInEaseOut,
};
use std::cell::Cell;

/// Core Animation moves the bars, so the app itself stays idle.
pub struct Equalizer {
    pub view: Retained<NSView>,
    bars: Vec<Retained<CALayer>>,
    playing: Cell<bool>,
}

impl Equalizer {
    pub const W: f64 = 15.0;
    pub const H: f64 = 14.0;

    pub fn new(mtm: MainThreadMarker) -> Self {
        let view = NSView::new(mtm);
        view.setWantsLayer(true);
        let bars = (0..4)
            .map(|i| {
                let bar = CALayer::new();
                bar.setBounds(CGRect::new(CGPoint::ZERO, CGSize::new(2.5, Self::H)));
                bar.setPosition(CGPoint::new(1.25 + i as f64 * 4.0, Self::H / 2.0));
                bar.setCornerRadius(1.25);
                set_scale_y(&bar, 0.22);
                if let Some(layer) = view.layer() {
                    layer.addSublayer(&bar);
                }
                bar
            })
            .collect();
        Equalizer { view, bars, playing: Cell::new(false) }
    }

    pub fn update(&self, playing: bool, color: &NSColor) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for bar in &self.bars {
            bar.setBackgroundColor(Some(&color.CGColor()));
        }
        CATransaction::commit();

        if self.playing.replace(playing) == playing {
            return;
        }
        let key = NSString::from_str("dance");
        // Uneven periods, so the bars never visibly repeat together.
        let beats = [(0.43, 0.75), (0.31, 1.0), (0.52, 0.85), (0.37, 0.6)];
        for (i, (bar, (duration, peak))) in self.bars.iter().zip(beats).enumerate() {
            bar.removeAnimationForKey(&key);
            let still = reduce_motion() && playing;
            set_scale_y(&bar, if still { [0.5, 0.9, 0.7, 0.4][i] } else { 0.22 });
            if !playing || still {
                continue;
            }
            let dance = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str(
                "transform.scale.y",
            )));
            unsafe {
                dance.setFromValue(Some(&NSNumber::new_f64(0.25)));
                dance.setToValue(Some(&NSNumber::new_f64(peak)));
                dance.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(
                    kCAMediaTimingFunctionEaseInEaseOut,
                )));
            }
            dance.setDuration(duration);
            dance.setAutoreverses(true);
            dance.setRepeatCount(f32::INFINITY);
            bar.addAnimation_forKey(&dance, Some(&key));
        }
    }
}

fn set_scale_y(layer: &CALayer, y: f64) {
    let key = NSString::from_str("transform.scale.y");
    unsafe { layer.setValue_forKeyPath(Some(&NSNumber::new_f64(y)), &key) };
}
