//! The build guide: the text of docs/2-build.mdx beside the parts that come in.

use std::collections::BTreeSet;

use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast as _;

use crate::data;
use crate::names::{Pieces, counted, name_of};
use crate::remembered::remembered;
use crate::scene::{Scene, Text};
use crate::steps::{CHAPTERS, StepId, stage};
use crate::view::Shown;

/// The number of the step in the address, such as #2-3.
fn asked(order: &[StepId]) -> usize {
    let hash = location().hash().unwrap_or_default();
    let wanted = hash.trim_start_matches('#');
    order
        .iter()
        .position(|s| s.to_string() == wanted)
        .unwrap_or(0)
}

#[component]
pub fn Guide() -> impl IntoView {
    let order = StoredValue::new(StepId::all());
    let last = order.with_value(Vec::len) - 1;
    let at = RwSignal::new(order.with_value(|o| asked(o)));
    let step = Memo::new(move |_| order.with_value(|o| o[at.get()]));
    let done = remembered::<BTreeSet<String>>("guide");
    let nodes = RwSignal::new(Vec::<Pieces>::new());
    let again = Trigger::new();
    let picked = RwSignal::new(None::<String>);

    let read = window_event_listener(ev::hashchange, move |_| {
        at.set(order.with_value(|o| asked(o)));
    });
    let go = move |to: usize| {
        let hash = order.with_value(|o| o[to.min(last)].to_string());
        // Only an address with odd signs is refused.
        let _ = location().set_hash(&hash);
    };
    let keys = window_event_listener(ev::keydown, move |e| {
        let typing = e
            .target()
            .is_some_and(|t| t.is_instance_of::<web_sys::HtmlInputElement>());
        if typing || e.meta_key() || e.ctrl_key() || e.alt_key() {
            return;
        }
        match e.key().as_str() {
            "ArrowRight" => go(at.get_untracked() + 1),
            "ArrowLeft" => go(at.get_untracked().saturating_sub(1)),
            _ => {}
        }
    });
    on_cleanup(move || {
        read.remove();
        keys.remove();
    });
    // On a phone the chapters are one row that scrolls sideways.
    Effect::new(move || {
        step.get();
        picked.set(None);
        let now = document().query_selector("#guide > nav [aria-current]");
        if let Ok(Some(now)) = now {
            let to = web_sys::ScrollIntoViewOptions::new();
            to.set_block(web_sys::ScrollLogicalPosition::Nearest);
            to.set_inline(web_sys::ScrollLogicalPosition::Center);
            now.scroll_into_view_with_scroll_into_view_options(&to);
        }
    });

    let staged = move || nodes.with(|n| stage(n, step.get()));
    let shown = Signal::derive(move || {
        again.track();
        let now = step.get().step();
        Shown {
            stage: staged(),
            view: now.view,
            through: now.through.clone(),
        }
    });
    let fresh = move || {
        let coming = staged().coming;
        nodes.with(|n| counted(n.iter().filter(|n| coming.contains_key(&n.name))))
    };
    let title = move || step.get().chapter().title();
    let is_done = move || done.with(|d| d.contains(&step.get().to_string()));

    let chapter = move |c: usize| {
        let steps = CHAPTERS[c].steps.len();
        let ready = move || {
            let ids = (0..steps).map(|step| StepId { chapter: c, step }.to_string());
            let ready = done.with(|d| ids.filter(|id| d.contains(id)).count());
            format!("{ready}/{steps}")
        };
        let current = move || (step.get().chapter == c).then_some("true");
        view! {
            <li>
                <a href=format!("#{}-1", c + 1) aria-current=current>
                    {CHAPTERS[c].title()}
                    <small>{ready}</small>
                </a>
            </li>
        }
    };
    let words = move || {
        let now = step.get();
        let section = data::GUIDE
            .iter()
            .find(|x| x.title == now.chapter().section);
        section.map(|section| {
            let intro = section.intro.iter().filter(|_| now.step == 0);
            view! {
                {intro.map(|l| view! { <p class="intro"><Text line=l.as_str()/></p> }).collect_view()}
                {section.steps[now.step].lines().map(|l| view! { <p><Text line=l/></p> }).collect_view()}
            }
        })
    };
    let list = move || {
        let fresh = fresh();
        (!fresh.is_empty()).then(|| {
            let part = |p: Pieces| view! { <li><b>{p.count} "×"</b> " " {p.name}</li> };
            view! {
                <h2>"In this step"</h2>
                <ul class="parts">{fresh.into_iter().map(part).collect_view()}</ul>
            }
        })
    };

    view! {
        <nav aria-label="Chapters">
            <ol>{(0..CHAPTERS.len()).map(chapter).collect_view()}</ol>
        </nav>
        <section class="stage" aria-label="3D view">
            <Scene
                label=Signal::derive(move || format!("{}, step {}", title(), step.get().step + 1))
                shown=shown
                nodes=nodes
                on_pick=Callback::new(move |part: Option<String>| {
                    picked.set(part.map(|p| name_of(&p).to_string()));
                })
            />
            <p class="hint" aria-live="polite">
                {move || {
                    picked.get().unwrap_or_else(|| "Drag to turn. Click a part for its name.".into())
                }}
            </p>
            <button type="button" class="button again" on:click=move |_| again.notify()>
                "Show again"
            </button>
        </section>
        <article class="step">
            <p class="count">
                {move || {
                    let now = step.get();
                    format!("{}, step {} of {}", title(), now.step + 1, now.chapter().steps.len())
                }}
            </p>
            {words}
            {list}
            <label class="tick">
                <input
                    type="checkbox"
                    prop:checked=is_done
                    on:change=move |e| {
                        let id = step.get_untracked().to_string();
                        done.update(|d| {
                            if event_target_checked(&e) { d.insert(id); } else { d.remove(&id); }
                        });
                    }
                />
                "Done"
            </label>
            <div class="pager">
                <button
                    type="button"
                    class="button"
                    disabled=move || at.get() == 0
                    on:click=move |_| go(at.get_untracked().saturating_sub(1))
                >
                    "Back"
                </button>
                <button
                    type="button"
                    class="button main"
                    disabled=move || at.get() == last
                    on:click=move |_| go(at.get_untracked() + 1)
                >
                    "Next step"
                </button>
            </div>
        </article>
    }
}
