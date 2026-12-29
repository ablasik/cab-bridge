//! The canvas with the 3D model, and the hand on it.

use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use dragon_bridge_scene::Orbit;
use leptos::prelude::*;
use leptos::{ev, html};
use threers::math::Vector2;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::closure::Closure;
use web_sys::HtmlCanvasElement;

use crate::names::Pieces;
use crate::view::{Shown, View};

/// With the version of the page, so that it never meets the model of another one.
fn model() -> String {
    let page = document().query_selector("[data-version]").ok().flatten();
    let version = page.and_then(|p| p.get_attribute("data-version"));
    format!("guide.glb.gz?v={}", version.unwrap_or_default())
}

/// A finger that went less than this, in pixels, has clicked and not dragged.
const CLICK: f32 = 4.0;

/// In the bits of the buttons of a pointer event.
const RIGHT_BUTTON: u16 = 2;

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

/// A finger or a button that is down.
struct Hand {
    pointer: i32,
    at: Vector2,
    /// All it went since it came down.
    way: f32,
}

fn place(e: &ev::PointerEvent) -> Vector2 {
    Vector2::new(e.offset_x() as f32, e.offset_y() as f32)
}

fn apart(a: Vector2, b: Vector2) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// A move of one finger or button, and the other finger if there is one.
struct Drag {
    from: Vector2,
    to: Vector2,
    other: Option<Vector2>,
    pan: bool,
    /// Of the canvas.
    height: f32,
}

impl Drag {
    /// Turns the desk with one finger, moves and zooms it with two.
    fn apply(&self, orbit: &mut Orbit) {
        let Self {
            from,
            to,
            other,
            pan,
            height,
        } = *self;
        let (right, down) = ((to.x - from.x) / height, (to.y - from.y) / height);
        if let Some(other) = other {
            orbit.zoom(apart(from, other).max(1.0) / apart(to, other).max(1.0));
            orbit.pan(right / 2.0, -down / 2.0);
        } else if pan {
            orbit.pan(right, -down);
        } else {
            orbit.turn_down_to(PI - 0.001, -right * TAU, -down * TAU);
        }
    }
}

/// The view, once it is there, and whether a frame is asked for already.
#[derive(Clone, Default)]
struct Drawing {
    view: Rc<RefCell<Option<View>>>,
    asked: Rc<RefCell<bool>>,
}

impl Drawing {
    /// Draws at the next frame, and goes on while something moves.
    fn redraw(&self) {
        if self.asked.replace(true) {
            return;
        }
        let drawing = self.clone();
        request_animation_frame(move || {
            drawing.asked.replace(false);
            let mut view = drawing.view.borrow_mut();
            let moves = view.as_mut().is_some_and(|v| v.draw(now()));
            drop(view);
            if moves {
                drawing.redraw();
            }
        });
    }

    /// Loads the model and takes every new size of the canvas.
    async fn open(
        self,
        canvas: HtmlCanvasElement,
        whole: bool,
        nodes: RwSignal<Vec<Pieces>>,
        failed: RwSignal<Option<String>>,
    ) {
        match View::open(canvas.clone(), &model(), whole).await {
            Ok(open) => {
                let found = open.nodes();
                self.view.replace(Some(open));
                nodes.set(found);
            }
            Err(e) => {
                failed.set(Some(format!("{e:?}")));
                return;
            }
        }
        let resized = Closure::<dyn Fn()>::new(move || {
            if let Some(v) = self.view.borrow_mut().as_mut() {
                v.resize();
            }
            self.redraw();
        });
        match web_sys::ResizeObserver::new(resized.as_ref().unchecked_ref()) {
            Ok(watch) => watch.observe(&canvas),
            Err(e) => leptos::logging::warn!("a new size of the window is not seen: {e:?}"),
        }
        // The canvas lives as long as the page.
        resized.forget();
    }
}

/// What the fingers, the buttons and the wheel do on the canvas.
#[derive(Clone)]
struct Pointers {
    drawing: Drawing,
    canvas: NodeRef<html::Canvas>,
    hands: Rc<RefCell<Vec<Hand>>>,
}

impl Pointers {
    fn down(&self, e: &ev::PointerEvent) {
        if let Some(canvas) = self.canvas.get_untracked()
            && let Err(refused) = canvas.set_pointer_capture(e.pointer_id())
        {
            // Without it a drag only ends at the edge.
            leptos::logging::warn!("the pointer is not captured: {refused:?}");
        }
        self.hands.borrow_mut().push(Hand {
            pointer: e.pointer_id(),
            at: place(e),
            way: 0.0,
        });
    }

    fn turn(&self, e: &ev::PointerEvent) {
        let mut hands = self.hands.borrow_mut();
        let moved = hands.iter_mut().find(|h| h.pointer == e.pointer_id());
        let Some(hand) = moved else { return };
        let from = std::mem::replace(&mut hand.at, place(e));
        hand.way += apart(from, hand.at);
        if hand.way < CLICK {
            return;
        }
        let to = hand.at;
        let other = hands.iter().find(|h| h.pointer != e.pointer_id());
        let canvas = self.canvas.get_untracked();
        let drag = Drag {
            from,
            to,
            other: other.map(|h| h.at),
            pan: e.buttons() & RIGHT_BUTTON != 0 || e.shift_key(),
            height: canvas.map_or(1.0, |c| c.client_height() as f32),
        };
        let mut view = self.drawing.view.borrow_mut();
        let Some(v) = view.as_mut() else { return };
        v.take();
        drag.apply(v.orbit_mut());
        drop(view);
        self.drawing.redraw();
    }

    /// A hand that did not drag has picked a part.
    fn up(&self, e: &ev::PointerEvent, on_pick: Option<Callback<Option<String>>>) {
        let mut hands = self.hands.borrow_mut();
        let Some(i) = hands.iter().position(|h| h.pointer == e.pointer_id()) else {
            return;
        };
        let Hand { at, way, .. } = hands.remove(i);
        let (Some(pick), Some(c)) = (on_pick, self.canvas.get_untracked()) else {
            return;
        };
        if way < CLICK && e.type_() == "pointerup" {
            let (w, h) = (c.client_width() as f32, c.client_height() as f32);
            let mut view = self.drawing.view.borrow_mut();
            let part = view.as_mut().and_then(|v| v.pick(at.x / w, at.y / h));
            drop(view);
            pick.run(part);
        }
    }

    fn wheel(&self, e: &ev::WheelEvent) {
        e.prevent_default();
        if let Some(v) = self.drawing.view.borrow_mut().as_mut() {
            v.take();
            #[expect(clippy::cast_possible_truncation, reason = "a turn of the wheel")]
            let turn = e.delta_y() as f32;
            v.orbit_mut().zoom(0.95_f32.powf(-turn / 60.0));
        }
        self.drawing.redraw();
    }
}

/// `nodes` gets the parts of the model once it is there.
#[component]
pub fn Scene(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] shown: Signal<Shown>,
    nodes: RwSignal<Vec<Pieces>>,
    /// Frame all parts, not only the new ones.
    #[prop(optional)]
    whole: bool,
    #[prop(optional)] on_pick: Option<Callback<Option<String>>>,
) -> impl IntoView {
    let canvas = NodeRef::<html::Canvas>::new();
    let drawing = Drawing::default();
    let failed = RwSignal::new(None::<String>);

    Effect::new({
        let drawing = drawing.clone();
        move || {
            let Some(canvas) = canvas.get() else { return };
            let opening = drawing.clone().open(canvas, whole, nodes, failed);
            wasm_bindgen_futures::spawn_local(opening);
        }
    });
    Effect::new({
        let drawing = drawing.clone();
        move || {
            if nodes.with(Vec::is_empty) {
                return;
            }
            shown.with(|s| {
                if let Some(v) = drawing.view.borrow_mut().as_mut() {
                    v.show(s, now());
                }
            });
            drawing.redraw();
        }
    });

    let pointers = Pointers {
        drawing,
        canvas,
        hands: Rc::default(),
    };
    let down = {
        let pointers = pointers.clone();
        move |e: ev::PointerEvent| pointers.down(&e)
    };
    let turn = {
        let pointers = pointers.clone();
        move |e: ev::PointerEvent| pointers.turn(&e)
    };
    let up = {
        let pointers = pointers.clone();
        move |e: ev::PointerEvent| pointers.up(&e, on_pick)
    };
    let cancel = up.clone();
    let wheel = move |e: ev::WheelEvent| pointers.wheel(&e);

    view! {
        <div class="scene">
            <canvas
                role="img"
                aria-label=label
                node_ref=canvas
                on:pointerdown=down
                on:pointermove=turn
                on:pointerup=up
                on:pointercancel=cancel
                on:wheel=wheel
                on:contextmenu=|e| e.prevent_default()
            ></canvas>
            <Waiting failed=failed nodes=nodes/>
        </div>
    }
}

/// What lies over the canvas as long as there is no model.
#[component]
fn Waiting(failed: RwSignal<Option<String>>, nodes: RwSignal<Vec<Pieces>>) -> impl IntoView {
    move || match failed.get() {
        Some(why) => {
            leptos::logging::error!("{why}");
            view! {
                <p class="wait">
                    "The 3D view does not start here. It needs WebGPU or WebGL 2 and the file with the model. "
                    "The same steps stand in " <a href="documents/2-build.html">"the chapter Build"</a> "."
                </p>
            }
                .into_any()
        }
        None if nodes.with(Vec::is_empty) => {
            view! { <p class="wait">"Loading the 3D model, 4.6 MB"</p> }.into_any()
        }
        None => ().into_any(),
    }
}

/// A line of the documents with its bold words, code and links.
#[component]
pub fn Text(line: &'static str) -> impl IntoView {
    use crate::text::{Inline, inline};
    let part = |part| match part {
        Inline::Plain(t) => t.into_any(),
        Inline::Strong(t) => view! { <strong>{t}</strong> }.into_any(),
        Inline::Code(t) => view! { <code>{t}</code> }.into_any(),
        Inline::Link { text, href } => {
            // A place without a chapter is in the chapter of the guide.
            let href = match href.strip_prefix('#') {
                Some(place) => format!("documents/2-build.html#{place}"),
                None => href,
            };
            view! { <a href=href>{text}</a> }.into_any()
        }
    };
    inline(line, "").into_iter().map(part).collect_view()
}
