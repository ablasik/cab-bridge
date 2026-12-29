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

use crate::names::Pieces;
use crate::view::{Shown, View};

const MODEL: &str = "guide.glb.gz";
/// A finger that went less than this, in pixels, has clicked and not dragged.
const CLICK: f32 = 4.0;

/// In the bits of the buttons of a pointer event.
const RIGHT_BUTTON: u16 = 2;

type Shared = Rc<RefCell<Option<View>>>;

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

/// Turns the desk with one finger, moves and zooms it with two. `height`: of the canvas.
fn drag(
    orbit: &mut Orbit,
    from: Vector2,
    hand: &Hand,
    other: Option<&Hand>,
    pan: bool,
    height: f32,
) {
    let to = hand.at;
    let (right, down) = ((to.x - from.x) / height, (to.y - from.y) / height);
    if let Some(other) = other {
        orbit.zoom(apart(from, other.at).max(1.0) / apart(to, other.at).max(1.0));
        orbit.pan(right / 2.0, -down / 2.0);
    } else if pan {
        orbit.pan(right, -down);
    } else {
        orbit.turn_down_to(PI - 0.001, -right * TAU, -down * TAU);
    }
}

/// Draws at the next frame, and goes on while something moves.
fn draw(view: &Shared, asked: &Rc<RefCell<bool>>) {
    if asked.replace(true) {
        return;
    }
    let (view, asked) = (view.clone(), asked.clone());
    request_animation_frame(move || {
        asked.replace(false);
        let moves = view.borrow_mut().as_mut().is_some_and(|v| v.draw(now()));
        if moves {
            draw(&view, &asked);
        }
    });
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
    let view: Shared = Rc::default();
    let asked: Rc<RefCell<bool>> = Rc::default();
    let failed = RwSignal::new(None::<String>);
    let redraw = {
        let (view, asked) = (view.clone(), asked.clone());
        move || draw(&view, &asked)
    };

    Effect::new({
        let (view, redraw) = (view.clone(), redraw.clone());
        move || {
            let Some(canvas) = canvas.get() else { return };
            let (view, redraw) = (view.clone(), redraw.clone());
            wasm_bindgen_futures::spawn_local(async move {
                match View::open(canvas.clone(), MODEL, whole).await {
                    Ok(open) => {
                        let found = open.nodes();
                        view.replace(Some(open));
                        nodes.set(found);
                    }
                    Err(e) => {
                        failed.set(Some(format!("{e:?}")));
                        return;
                    }
                }
                let resized = Closure::<dyn Fn()>::new(move || {
                    if let Some(v) = view.borrow_mut().as_mut() {
                        v.resize();
                    }
                    redraw();
                });
                let watch = web_sys::ResizeObserver::new(resized.as_ref().unchecked_ref());
                if let Ok(watch) = watch {
                    watch.observe(&canvas);
                }
                // The canvas lives as long as the page.
                resized.forget();
            });
        }
    });
    Effect::new({
        let (view, redraw) = (view.clone(), redraw.clone());
        move || {
            if nodes.with(Vec::is_empty) {
                return;
            }
            shown.with(|s| {
                if let Some(v) = view.borrow_mut().as_mut() {
                    v.show(s, now());
                }
            });
            redraw();
        }
    });

    let hands = Rc::new(RefCell::new(Vec::<Hand>::new()));
    let height = move || {
        canvas
            .get_untracked()
            .map_or(1.0, |c| c.client_height() as f32)
    };
    let down = {
        let hands = hands.clone();
        move |e: ev::PointerEvent| {
            if let Some(canvas) = canvas.get_untracked() {
                // Without it a drag only ends at the edge.
                let _ = canvas.set_pointer_capture(e.pointer_id());
            }
            hands.borrow_mut().push(Hand {
                pointer: e.pointer_id(),
                at: place(&e),
                way: 0.0,
            });
        }
    };
    let turn = {
        let (view, redraw, hands) = (view.clone(), redraw.clone(), hands.clone());
        move |e: ev::PointerEvent| {
            let mut hands = hands.borrow_mut();
            let moved = hands.iter_mut().find(|h| h.pointer == e.pointer_id());
            let Some(hand) = moved else { return };
            let from = std::mem::replace(&mut hand.at, place(&e));
            hand.way += apart(from, hand.at);
            if hand.way < CLICK {
                return;
            }
            let mut view = view.borrow_mut();
            let Some(v) = view.as_mut() else { return };
            v.take();
            let (mine, others): (Vec<&Hand>, Vec<&Hand>) =
                hands.iter().partition(|h| h.pointer == e.pointer_id());
            let pan = e.buttons() & RIGHT_BUTTON != 0 || e.shift_key();
            drag(
                &mut v.orbit,
                from,
                mine[0],
                others.first().copied(),
                pan,
                height(),
            );
            drop(view);
            redraw();
        }
    };
    let up = {
        let (view, hands) = (view.clone(), hands.clone());
        move |e: ev::PointerEvent| {
            let mut hands = hands.borrow_mut();
            let Some(i) = hands.iter().position(|h| h.pointer == e.pointer_id()) else {
                return;
            };
            let Hand { at, way, .. } = hands.remove(i);
            let (Some(pick), Some(c)) = (on_pick, canvas.get_untracked()) else {
                return;
            };
            if way < CLICK && e.type_() == "pointerup" {
                let (w, h) = (c.client_width() as f32, c.client_height() as f32);
                let mut view = view.borrow_mut();
                let part = view.as_mut().and_then(|v| v.pick(at.x / w, at.y / h));
                drop(view);
                pick.run(part);
            }
        }
    };
    let wheel = move |e: ev::WheelEvent| {
        e.prevent_default();
        if let Some(v) = view.borrow_mut().as_mut() {
            v.take();
            #[expect(clippy::cast_possible_truncation, reason = "a turn of the wheel")]
            let turn = e.delta_y() as f32;
            v.orbit.zoom(0.95_f32.powf(-turn / 60.0));
        }
        redraw();
    };

    view! {
        <div class="scene" role="img" aria-label=label>
            <canvas
                node_ref=canvas
                on:pointerdown=down
                on:pointermove=turn
                on:pointerup=up.clone()
                on:pointercancel=up
                on:wheel=wheel
                on:contextmenu=|e| e.prevent_default()
            ></canvas>
            {move || match failed.get() {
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
                    view! { <p class="wait">"Loading the 3D model, 5.5 MB"</p> }.into_any()
                }
                None => ().into_any(),
            }}
        </div>
    }
}

/// A line of the documents with its bold words, code and links.
#[component]
pub fn Text(#[prop(into)] line: String) -> impl IntoView {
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
    inline(&line, "").into_iter().map(part).collect_view()
}
