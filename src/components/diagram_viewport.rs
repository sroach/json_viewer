//! Shared zoom/pan/fit viewport for diagram views (graph + entity views).
//!
//! Implements Apple-style direct manipulation: pointer-anchored wheel zoom,
//! eased (easeInEaseOut, ~280ms) tweens for programmatic zoom changes,
//! pointer-capture panning that works for mouse and touch, and a one-shot
//! ResizeObserver-driven initial fit. Views apply
//! [`DiagramViewport::transform_svg`] (SVG `<g>` attribute) or
//! [`DiagramViewport::transform_css`] (HTML style property) to their diagram
//! layer.

use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{PointerEvent, WheelEvent};

/// State for the active zoom/pan tween driven by requestAnimationFrame
#[derive(Default)]
struct ViewTween {
    from_zoom: f64,
    from_pan_x: f64,
    from_pan_y: f64,
    to_zoom: f64,
    to_pan_x: f64,
    to_pan_y: f64,
    start_ts: Option<f64>,
}

/// Apple's standard easeInEaseOut curve
fn ease_in_out(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Fit zoom/pan that centers `content_w × content_h` inside `cw × ch`
pub fn compute_fit(cw: f64, ch: f64, content_w: f64, content_h: f64) -> (f64, f64, f64) {
    let zoom = (cw / content_w).min(ch / content_h).min(1.0).max(0.05);
    let scaled_w = content_w * zoom;
    let scaled_h = content_h * zoom;
    let pan_x = (cw - scaled_w) / 2.0;
    let pan_y = (ch - scaled_h) / 2.0;
    (zoom, pan_x, pan_y)
}

/// Zoom factor per pixel of scroll delta. Exponential mapping keeps small
/// trackpad deltas and large mouse-wheel deltas proportional: a full
/// trackpad swipe accumulates smoothly across its many events, while one
/// mouse notch (~100px) is a comfortable single step.
const WHEEL_ZOOM_SENSITIVITY: f64 = 0.0015;

/// Higher sensitivity for trackpad pinch gestures, which arrive as ctrl+wheel
/// events with much smaller deltas than a two-finger scroll.
const PINCH_ZOOM_SENSITIVITY: f64 = 0.0075;

/// Multiplier converting `deltaMode == 1` (lines) to pixels — Firefox mouse
/// wheels report whole lines instead of pixels.
const LINE_MODE_PX: f64 = 16.0;

/// Multiplier converting `deltaMode == 2` (pages) to pixels.
const PAGE_MODE_PX: f64 = 600.0;

/// Pan values that keep the content point under (px, py) fixed while the
/// zoom moves from `old_zoom` to `new_zoom` (container coordinates).
fn anchored_pan(
    old_zoom: f64,
    new_zoom: f64,
    px: f64,
    pan_x: f64,
    py: f64,
    pan_y: f64,
) -> (f64, f64) {
    let content_x = (px - pan_x) / old_zoom;
    let content_y = (py - pan_y) / old_zoom;
    (px - content_x * new_zoom, py - content_y * new_zoom)
}

/// Multiplicative zoom factor for a wheel/pinch event. Negative delta (scroll
/// up / pinch out) zooms in. Per-event exponent is clamped so an outlier
/// delta can't jump the zoom in one frame.
fn wheel_zoom_factor(delta_y: f64, delta_mode: u32, ctrl_key: bool) -> f64 {
    let delta = match delta_mode {
        1 => delta_y * LINE_MODE_PX,
        2 => delta_y * PAGE_MODE_PX,
        _ => delta_y,
    };
    let sensitivity = if ctrl_key { PINCH_ZOOM_SENSITIVITY } else { WHEEL_ZOOM_SENSITIVITY };
    (-delta * sensitivity).clamp(-1.0, 1.0).exp()
}

/// Light-appearance override appended to every embedded/download SVG `<style>`
/// block. The base styles reference the `--graph-*` tokens with dark hex
/// fallbacks; this block redefines those tokens for standalone SVGs viewed
/// under a light OS appearance, mirroring the light block in app.css.
pub const SVG_LIGHT_THEME: &str = "@media (prefers-color-scheme: light){:root{--graph-canvas-bg:#F2F2F7;--graph-card-fill:#FFFFFF;--graph-card-header-bg:#F2F2F7;--graph-card-hairline:rgba(60,60,67,0.29);--graph-title:#8944AB;--graph-key:#8944AB;--graph-string:#D70015;--graph-number:#0062CC;--graph-boolean:#8944AB;--graph-null:#6C6C70;--graph-edge:#8E8E93;--graph-edge-label:#6C6C70;--text-primary:#1C1C1E;}}";

/// ResizeObserver callback type; kept alive by the holder inside the viewport
type MeasureCallback = Closure<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>;

/// Zoom/pan viewport shared by diagram views. Clones share the same underlying
/// state — everything lives in signals / `Rc`.
#[derive(Clone)]
pub struct DiagramViewport {
    /// Measured container width (px)
    pub container_width: RwSignal<f64>,
    /// Measured container height (px)
    pub container_height: RwSignal<f64>,
    /// Current zoom level
    pub zoom: RwSignal<f64>,
    /// Current horizontal pan (px)
    pub pan_x: RwSignal<f64>,
    /// Current vertical pan (px)
    pub pan_y: RwSignal<f64>,
    container_ref: NodeRef<leptos::html::Div>,
    is_panning: RwSignal<bool>,
    pan_start: RwSignal<(f64, f64)>,
    animate_to: Rc<dyn Fn(f64, f64, f64)>,
    zoom_anchored_at: Rc<dyn Fn(f64, f64, f64)>,
    zoom_direct_anchored: Rc<dyn Fn(f64, f64, f64)>,
    cancel_animation: Rc<dyn Fn()>,
    observer_holder: Rc<RefCell<Option<(MeasureCallback, web_sys::ResizeObserver)>>>,
}

impl DiagramViewport {
    /// New viewport at zoom 1.0, pan (0, 0)
    pub fn new() -> Self {
        let container_width = RwSignal::new(800.0);
        let container_height = RwSignal::new(600.0);
        let zoom = RwSignal::new(1.0);
        let pan_x = RwSignal::new(0.0);
        let pan_y = RwSignal::new(0.0);
        let container_ref = NodeRef::<leptos::html::Div>::new();
        let is_panning = RwSignal::new(false);
        let pan_start = RwSignal::new((0.0f64, 0.0f64));

        let anim_handle: Rc<RefCell<Option<i32>>> = Rc::new(RefCell::new(None));

        let cancel_animation: Rc<dyn Fn()> = {
            let anim_handle = anim_handle.clone();
            Rc::new(move || {
                if let Some(h) = anim_handle.borrow_mut().take() {
                    if let Some(win) = web_sys::window() {
                        let _ = win.cancel_animation_frame(h);
                    }
                }
            })
        };

        // Single persistent requestAnimationFrame loop drives the tween. Each
        // new target cancels the pending frame and retargets from the current
        // interpolated values, so rapid wheel input stays smooth without leaks.
        let tween = Rc::new(RefCell::new(ViewTween::default()));
        let tick_cell: Rc<RefCell<Option<Closure<dyn Fn(f64)>>>> = Rc::new(RefCell::new(None));
        let tick_weak = Rc::downgrade(&tick_cell);
        let anim_handle_for_tick = anim_handle.clone();
        let tween_for_tick = tween.clone();

        let tick_closure: Closure<dyn Fn(f64)> = Closure::wrap(Box::new(move |ts: f64| {
            let mut st = tween_for_tick.borrow_mut();
            if st.start_ts.is_none() {
                st.start_ts = Some(ts);
            }
            let t0 = st.start_ts.unwrap_or(ts);
            let progress = ((ts - t0) / 280.0).clamp(0.0, 1.0);
            let eased = ease_in_out(progress);
            zoom.set(st.from_zoom + (st.to_zoom - st.from_zoom) * eased);
            pan_x.set(st.from_pan_x + (st.to_pan_x - st.from_pan_x) * eased);
            pan_y.set(st.from_pan_y + (st.to_pan_y - st.from_pan_y) * eased);
            if progress < 1.0 {
                if let Some(cell) = tick_weak.upgrade() {
                    if let Some(cb) = cell.borrow().as_ref() {
                        if let Some(win) = web_sys::window() {
                            let h = win
                                .request_animation_frame(cb.as_ref().unchecked_ref())
                                .unwrap();
                            *anim_handle_for_tick.borrow_mut() = Some(h);
                        }
                    }
                }
            }
        }) as Box<dyn Fn(f64)>);
        *tick_cell.borrow_mut() = Some(tick_closure);

        // Tween zoom/pan toward a target with an eased requestAnimationFrame loop
        let animate_to: Rc<dyn Fn(f64, f64, f64)> = Rc::new({
            let tween = tween.clone();
            let anim_handle = anim_handle.clone();
            let tick_cell = tick_cell.clone();
            move |target_zoom: f64, target_pan_x: f64, target_pan_y: f64| {
                // Cancel the pending frame so only one loop is ever in flight
                if let Some(h) = anim_handle.borrow_mut().take() {
                    if let Some(win) = web_sys::window() {
                        let _ = win.cancel_animation_frame(h);
                    }
                }
                let mut st = tween.borrow_mut();
                st.from_zoom = zoom.get();
                st.from_pan_x = pan_x.get();
                st.from_pan_y = pan_y.get();
                st.to_zoom = target_zoom;
                st.to_pan_x = target_pan_x;
                st.to_pan_y = target_pan_y;
                st.start_ts = None;
                if let Some(cb) = tick_cell.borrow().as_ref() {
                    if let Some(win) = web_sys::window() {
                        let h = win
                            .request_animation_frame(cb.as_ref().unchecked_ref())
                            .unwrap();
                        *anim_handle.borrow_mut() = Some(h);
                    }
                }
            }
        });

        // Anchor a zoom change at a point (px, py) in container coordinates so
        // the content under that point stays fixed while zooming.
        let animate_for_anchor = animate_to.clone();
        let zoom_anchored_at: Rc<dyn Fn(f64, f64, f64)> = Rc::new({
            move |new_zoom: f64, px: f64, py: f64| {
                let old_zoom = zoom.get();
                if (new_zoom - old_zoom).abs() < f64::EPSILON {
                    return;
                }
                let (new_pan_x, new_pan_y) =
                    anchored_pan(old_zoom, new_zoom, px, pan_x.get(), py, pan_y.get());
                animate_for_anchor(new_zoom, new_pan_x, new_pan_y);
            }
        });

        // Instant (un-animated) anchored zoom for wheel/pinch gestures. Going
        // through the tween here made continuous trackpad input crawl: every
        // wheel event retargeted the 280ms ease from a barely-advanced value,
        // so a whole swipe only moved the zoom a few percent. Direct
        // manipulation should track the input 1:1.
        let cancel_for_direct = cancel_animation.clone();
        let zoom_direct_anchored: Rc<dyn Fn(f64, f64, f64)> = Rc::new({
            move |new_zoom: f64, px: f64, py: f64| {
                cancel_for_direct();
                let old_zoom = zoom.get();
                if (new_zoom - old_zoom).abs() < f64::EPSILON {
                    return;
                }
                let (new_pan_x, new_pan_y) =
                    anchored_pan(old_zoom, new_zoom, px, pan_x.get(), py, pan_y.get());
                zoom.set(new_zoom);
                pan_x.set(new_pan_x);
                pan_y.set(new_pan_y);
            }
        });

        Self {
            container_width,
            container_height,
            zoom,
            pan_x,
            pan_y,
            container_ref,
            is_panning,
            pan_start,
            animate_to,
            zoom_anchored_at,
            zoom_direct_anchored,
            cancel_animation,
            observer_holder: Rc::new(RefCell::new(None)),
        }
    }

    /// Ref to attach to the diagram container element (`node_ref`)
    pub fn container_ref(&self) -> NodeRef<leptos::html::Div> {
        self.container_ref
    }

    /// Memoized SVG `transform` attribute for the diagram layer
    /// (`<g transform=...>` — unitless)
    pub fn transform_svg(&self) -> Memo<String> {
        let (pan_x, pan_y, zoom) = (self.pan_x, self.pan_y, self.zoom);
        Memo::new(move |_| {
            format!(
                "translate({}, {}) scale({})",
                pan_x.get(),
                pan_y.get(),
                zoom.get()
            )
        })
    }

    /// Memoized CSS `transform` property for the diagram layer (HTML element)
    pub fn transform_css(&self) -> Memo<String> {
        let (pan_x, pan_y, zoom) = (self.pan_x, self.pan_y, self.zoom);
        Memo::new(move |_| {
            format!(
                "translate({}px, {}px) scale({})",
                pan_x.get(),
                pan_y.get(),
                zoom.get()
            )
        })
    }

    /// Zoom in one step, anchored at the container center
    pub fn zoom_in(&self) {
        let new_zoom: f64 = (self.zoom.get() * 1.25_f64).min(5.0_f64);
        let cx = self.container_width.get() / 2.0;
        let cy = self.container_height.get() / 2.0;
        (self.zoom_anchored_at)(new_zoom, cx, cy);
    }

    /// Zoom out one step, anchored at the container center
    pub fn zoom_out(&self) {
        let new_zoom: f64 = (self.zoom.get() / 1.25_f64).max(0.05_f64);
        let cx = self.container_width.get() / 2.0;
        let cy = self.container_height.get() / 2.0;
        (self.zoom_anchored_at)(new_zoom, cx, cy);
    }

    /// Animate to the zoom/pan that fits `content_w × content_h` in the container
    pub fn fit_to_view(&self, content_w: f64, content_h: f64) {
        let (f_zoom, f_pan_x, f_pan_y) = compute_fit(
            self.container_width.get(),
            self.container_height.get(),
            content_w,
            content_h,
        );
        (self.animate_to)(f_zoom, f_pan_x, f_pan_y);
    }

    /// Pointer-down handler: cancels any in-flight animation and starts
    /// pointer-capture panning (works for mouse and touch)
    pub fn on_pointerdown(&self) -> impl Fn(PointerEvent) + Clone + use<> {
        let cancel_animation = self.cancel_animation.clone();
        let is_panning = self.is_panning;
        let pan_start = self.pan_start;
        move |ev: PointerEvent| {
            // Ignore gestures that start on the floating toolbar (buttons,
            // zoom readout). Taking pointer capture there would retarget the
            // derived click event to the container, so the button's click
            // handler would never fire (e.g. entity view toolbar).
            if let Some(target) = ev
                .target()
                .and_then(|t| t.dyn_ref::<web_sys::Element>().cloned())
            {
                if target
                    .closest(".diagram-controls")
                    .ok()
                    .flatten()
                    .is_some()
                {
                    return;
                }
            }
            if ev.button() == 0 {
                // Stop any in-flight zoom animation before direct manipulation
                cancel_animation();
                is_panning.set(true);
                pan_start.set((ev.client_x() as f64, ev.client_y() as f64));
                if let Some(el) = ev
                    .current_target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                {
                    let _ = el.set_pointer_capture(ev.pointer_id());
                }
            }
        }
    }

    /// Pointer-move handler: pans while dragging
    pub fn on_pointermove(&self) -> impl Fn(PointerEvent) + use<> {
        let is_panning = self.is_panning;
        let pan_x = self.pan_x;
        let pan_y = self.pan_y;
        let pan_start = self.pan_start;
        move |ev: PointerEvent| {
            if is_panning.get() {
                let (sx, sy) = pan_start.get();
                let dx = ev.client_x() as f64 - sx;
                let dy = ev.client_y() as f64 - sy;
                pan_x.set(pan_x.get() + dx);
                pan_y.set(pan_y.get() + dy);
                pan_start.set((ev.client_x() as f64, ev.client_y() as f64));
            }
        }
    }

    /// Pointer-up handler: ends panning and releases pointer capture
    pub fn on_pointerup(&self) -> impl Fn(PointerEvent) + Copy + use<> {
        let is_panning = self.is_panning;
        move |ev: PointerEvent| {
            is_panning.set(false);
            if let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            {
                let _ = el.release_pointer_capture(ev.pointer_id());
            }
        }
    }

    /// Wheel handler: pointer-anchored zoom. The pointer position is computed
    /// relative to the container element, so anchoring stays correct even when
    /// the event originates from a descendant.
    pub fn on_wheel(&self) -> impl Fn(WheelEvent) + use<> {
        let zoom = self.zoom;
        let zoom_direct_anchored = self.zoom_direct_anchored.clone();
        let container_ref = self.container_ref;
        move |ev: WheelEvent| {
            ev.prevent_default();
            // Magnitude-proportional, delta-mode aware; pinch gestures
            // (ctrl+wheel) get a higher sensitivity.
            let factor =
                wheel_zoom_factor(ev.delta_y(), ev.delta_mode(), ev.ctrl_key());
            let new_zoom: f64 = (zoom.get() * factor).min(5.0).max(0.05);
            let (pointer_x, pointer_y) = match container_ref.get() {
                Some(el) => {
                    let rect = el.get_bounding_client_rect();
                    (ev.client_x() as f64 - rect.x(), ev.client_y() as f64 - rect.y())
                }
                None => (ev.offset_x() as f64, ev.offset_y() as f64),
            };
            zoom_direct_anchored(new_zoom, pointer_x, pointer_y);
        }
    }

    /// Measures the container with a ResizeObserver and animates the initial
    /// fit; replaces a one-shot timeout (which would leak its closure and
    /// could flash un-fitted content). Call once during component setup. The
    /// observer unobserves itself after the first measurement; the closure is
    /// kept alive until the component is torn down.
    pub fn fit_on_mount(&self, content_w: f64, content_h: f64) {
        let cref = self.container_ref;
        let cw_signal = self.container_width;
        let ch_signal = self.container_height;
        let anim = self.animate_to.clone();
        let holder_for_effect = self.observer_holder.clone();
        Effect::new(move |_| {
            if let Some(div) = cref.get() {
                let div_cb = div.clone();
                let done = Rc::new(RefCell::new(false));
                let done_cb = done.clone();
                let anim = anim.clone();

                let callback = Closure::wrap(Box::new(
                    move |entries: js_sys::Array,
                          observer: web_sys::ResizeObserver| {
                        if *done_cb.borrow() {
                            return;
                        }
                        if let Some(entry) =
                            entries.get(0).dyn_ref::<web_sys::ResizeObserverEntry>()
                        {
                            let cw = entry.content_rect().width();
                            let ch = entry.content_rect().height();
                            if cw > 0.0 && ch > 0.0 {
                                *done_cb.borrow_mut() = true;
                                let _ = observer.unobserve(&div_cb);
                                cw_signal.set(cw);
                                ch_signal.set(ch);
                                let (f_zoom, f_pan_x, f_pan_y) =
                                    compute_fit(cw, ch, content_w, content_h);
                                // Eased initial fit instead of a snap
                                anim(f_zoom, f_pan_x, f_pan_y);
                            }
                        }
                    },
                ) as Box<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>);

                if let Ok(obs) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
                    let _ = obs.observe(&div);
                    // Storing the callback + observer in the holder keeps the
                    // JS function alive until the component is torn down.
                    *holder_for_effect.borrow_mut() = Some((callback, obs));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_small_trackpad_delta_when_converting_to_factor_then_it_is_mild() {
        // A typical trackpad event delta (~4px) should nudge, not jump.
        // Positive delta = scroll down = zoom out, so factor < 1.
        let factor = wheel_zoom_factor(4.0, 0, false);
        assert!(factor < 1.0);
        assert!(factor > 0.98);
    }

    #[test]
    fn given_swipe_of_many_events_when_accumulated_then_zoom_grows_fast() {
        // 60 trackpad events of 4px each over a ~1s swipe should compound
        // to a clearly visible zoom change (was ~1-2% before the fix)
        let per_event = wheel_zoom_factor(-4.0, 0, false); // zoom-in direction
        assert!(per_event.powi(60) > 1.4);
    }

    #[test]
    fn given_mouse_notch_when_converting_to_factor_then_zoom_steps_comfortably() {
        // One mouse-wheel notch (~100px up) → a comfortable single step
        let factor = wheel_zoom_factor(-100.0, 0, false);
        assert!(factor > 1.1);
        assert!(factor < 1.25);
    }

    #[test]
    fn given_scroll_directions_when_converting_to_factor_then_reciprocals() {
        let up = wheel_zoom_factor(-100.0, 0, false);
        let down = wheel_zoom_factor(100.0, 0, false);
        assert!(up > 1.0);
        assert!(down < 1.0);
        assert!((down - 1.0 / up).abs() < 1e-9);
    }

    #[test]
    fn given_line_delta_mode_when_converting_then_it_is_scaled_to_pixels() {
        // Firefox reports lines; 3 lines ≈ 48px → bigger step than a 3px delta
        // (zoom-out direction, so the bigger step means a smaller factor)
        let lines = wheel_zoom_factor(3.0, 1, false);
        let pixels = wheel_zoom_factor(3.0, 0, false);
        assert!(lines < pixels);
    }

    #[test]
    fn given_pinch_event_when_converting_to_factor_then_sensitivity_is_higher() {
        // Compare zoom-in direction: pinch moves more per event than scroll
        let pinch = wheel_zoom_factor(-4.0, 0, true);
        let scroll = wheel_zoom_factor(-4.0, 0, false);
        assert!(pinch > scroll);
    }

    #[test]
    fn given_outlier_delta_when_converting_to_factor_then_exponent_is_clamped() {
        // A huge delta can't jump more than one clamped step in a single event
        let max_in = wheel_zoom_factor(-100_000.0, 0, false);
        assert!((max_in - (1.0f64).exp()).abs() < 1e-9);
        let max_out = wheel_zoom_factor(100_000.0, 0, false);
        assert!((max_out - (-1.0f64).exp()).abs() < 1e-9);
    }

    #[test]
    fn given_zoom_change_when_computing_anchored_pan_then_anchor_point_stays_fixed() {
        let (old_zoom, new_zoom) = (1.0, 2.0);
        let (pan_x, pan_y) = (30.0, 40.0);
        let (px, py) = (120.0, 90.0);
        let (new_pan_x, new_pan_y) = anchored_pan(old_zoom, new_zoom, px, pan_x, py, pan_y);
        // Content point under the anchor before and after must coincide
        let before_x = (px - pan_x) / old_zoom;
        let after_x = (px - new_pan_x) / new_zoom;
        let before_y = (py - pan_y) / old_zoom;
        let after_y = (py - new_pan_y) / new_zoom;
        assert!((before_x - after_x).abs() < 1e-9);
        assert!((before_y - after_y).abs() < 1e-9);
    }
}