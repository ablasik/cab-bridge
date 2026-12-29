//! The build guide: the text of docs/2-build.mdx beside the parts that come in.

use std::collections::BTreeSet;

use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast as _;

use crate::data;
use crate::names::{counted, name_of};
use crate::remembered::remembered;
use crate::scene::{Scene, Text};
use crate::steps::{CHAPTERS, stage};
use crate::view::Shown;

/// Every step as chapter and step.
fn order() -> Vec<(usize, usize)> {
    let steps = |(c, chapter): (usize, &crate::steps::Chapter)| {
        (0..chapter.steps.len()).map(move |s| (c, s))
    };
    CHAPTERS.iter().enumerate().flat_map(steps).collect()
}

fn id((chapter, step): (usize, usize)) -> String {
    format!("{}-{}", chapter + 1, step + 1)
}

/// The number of the step in the address, such as #2-3.
fn asked(order: &[(usize, usize)]) -> usize {
    let hash = location().hash().unwrap_or_default();
    let wanted = hash.trim_start_matches('#');
    order.iter().position(|s| id(*s) == wanted).unwrap_or(0)
}

#[component]
pub fn Guide() -> impl IntoView {
    let order = StoredValue::new(order());
    let last = order.with_value(Vec::len) - 1;
    let at = RwSignal::new(order.with_value(|o| asked(o)));
    let step = Memo::new(move |_| order.with_value(|o| o[at.get()]));
    let done = remembered::<BTreeSet<String>>("guide");
    let nodes = RwSignal::new(Vec::<(String, u32)>::new());
    let again = Trigger::new();
    let picked = RwSignal::new(None::<String>);

    let read = window_event_listener(ev::hashchange, move |_| {
        at.set(order.with_value(|o| asked(o)));
    });
    let go = move |to: usize| {
        let hash = order.with_value(|o| id(o[to.min(last)]));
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

    let staged = move || {
        let (chapter, step) = step.get();
        let names: Vec<_> = nodes.with(|n| n.iter().map(|(name, _)| name.clone()).collect());
        stage(&names, chapter, step)
    };
    let shown = Signal::derive(move || {
        again.track();
        let (chapter, s) = step.get();
        let now = &CHAPTERS[chapter].steps[s];
        Shown {
            stage: staged(),
            view: now.view,
            through: now.through.clone(),
        }
    });
    let fresh = move || {
        let coming = staged().coming;
        nodes.with(|n| {
            let new = n.iter().filter(|(name, _)| coming.contains_key(name));
            let list = counted(new.map(|(name, copies)| (name.as_str(), *copies)));
            list.into_iter()
                .map(|(name, n)| (name.to_string(), n))
                .collect::<Vec<_>>()
        })
    };
    let title = move || CHAPTERS[step.get().0].title();
    let is_done = move || done.with(|d| d.contains(&id(step.get())));

    let chapter = move |c: usize| {
        let steps = CHAPTERS[c].steps.len();
        let ready = move || {
            let ready =
                |d: &BTreeSet<String>| (0..steps).filter(|s| d.contains(&id((c, *s)))).count();
            format!("{}/{steps}", done.with(ready))
        };
        let current = move || (step.get().0 == c).then_some("true");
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
        let (chapter, s) = step.get();
        let section = data::GUIDE
            .iter()
            .find(|x| x.title == CHAPTERS[chapter].section);
        section.map(|section| {
            let intro = section.intro.iter().filter(|_| s == 0);
            view! {
                {intro.map(|l| view! { <p class="intro"><Text line=l.as_str()/></p> }).collect_view()}
                {section.steps[s].lines().map(|l| view! { <p><Text line=l/></p> }).collect_view()}
            }
        })
    };
    let list = move || {
        let fresh = fresh();
        (!fresh.is_empty()).then(|| {
            let part = |(name, n)| view! { <li><b>{n} "×"</b> " " {name}</li> };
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
                label=Signal::derive(move || format!("{}, step {}", title(), step.get().1 + 1))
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
                    let (chapter, s) = step.get();
                    format!("{}, step {} of {}", title(), s + 1, CHAPTERS[chapter].steps.len())
                }}
            </p>
            {words}
            {list}
            <label class="tick">
                <input
                    type="checkbox"
                    prop:checked=is_done
                    on:change=move |e| {
                        let id = id(step.get_untracked());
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
