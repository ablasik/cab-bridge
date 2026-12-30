//! The build guide: the text of docs/2-build.mdx beside the parts that come in.

use std::collections::BTreeSet;

use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast as _;

use crate::data;
use crate::names::{Pieces, counted, name_of};
use crate::remembered::remembered;
use crate::scene::{Scene, Text};
use crate::steps::{CHAPTERS, Chapter, StepId, stage};
use crate::view::Shown;

type Done = RwSignal<BTreeSet<String>>;

/// The steps of the guide in their order, and the one that is read.
#[derive(Clone, Copy)]
struct Reading {
    order: StoredValue<Vec<StepId>>,
    at: RwSignal<usize>,
}

impl Reading {
    fn new() -> Self {
        let order = StoredValue::new(StepId::all());
        let at = RwSignal::new(order.with_value(|o| asked(o)));
        Self { order, at }
    }

    fn last(self) -> usize {
        self.order.with_value(Vec::len) - 1
    }

    #[expect(
        clippy::indexing_slicing,
        reason = "`at` comes from `asked` and `go`, both stay below the length"
    )]
    fn step(self) -> StepId {
        self.order.with_value(|o| o[self.at.get()])
    }

    /// Takes the step that the address names.
    fn follow_address(self) {
        self.at.set(self.order.with_value(|o| asked(o)));
    }

    fn go(self, to: usize) {
        let to = to.min(self.last());
        let hash = self
            .order
            .with_value(|o| o.get(to).map(ToString::to_string));
        let Some(hash) = hash else {
            return;
        };
        // Only an address with odd signs is refused.
        if let Err(e) = location().set_hash(&hash) {
            leptos::logging::warn!("the step {hash} is not in the address: {e:?}");
        }
    }

    fn on(self) {
        self.go(self.at.get_untracked() + 1);
    }

    fn back(self) {
        self.go(self.at.get_untracked().saturating_sub(1));
    }
}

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
    let reading = Reading::new();
    let step = Memo::new(move |_| reading.step());
    let done = remembered::<BTreeSet<String>>("guide");
    let nodes = RwSignal::new(Vec::<Pieces>::new());

    let read = window_event_listener(ev::hashchange, move |_| reading.follow_address());
    let keys = window_event_listener(ev::keydown, move |e| {
        // The box "Done" keeps the focus after a click, and takes no arrows.
        let typing = e.target().is_some_and(|t| {
            t.dyn_ref::<web_sys::HtmlInputElement>()
                .is_some_and(|input| input.type_() != "checkbox")
        });
        if typing || e.meta_key() || e.ctrl_key() || e.alt_key() {
            return;
        }
        match e.key().as_str() {
            "ArrowRight" => reading.on(),
            "ArrowLeft" => reading.back(),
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
        let now = document().query_selector("#guide > nav [aria-current]");
        if let Ok(Some(now)) = now {
            let to = web_sys::ScrollIntoViewOptions::new();
            to.set_block(web_sys::ScrollLogicalPosition::Nearest);
            to.set_inline(web_sys::ScrollLogicalPosition::Center);
            now.scroll_into_view_with_scroll_into_view_options(&to);
        }
        // The next step begins at its beginning.
        if let Ok(Some(article)) = document().query_selector("#guide > article") {
            article.set_scroll_top(0);
        }
    });

    view! {
        <nav aria-label="Chapters">
            <ol>
                {CHAPTERS.iter().enumerate().map(|(c, of)| chapter_link(c, of, step, done)).collect_view()}
            </ol>
        </nav>
        <Model step=step nodes=nodes/>
        <article class="step">
            <StepText step=step nodes=nodes/>
            <Tick step=step done=done/>
            <Pager reading=reading/>
        </article>
    }
}

/// A chapter in the list, with how many of its steps are done.
fn chapter_link(
    c: usize,
    chapter: &'static Chapter,
    step: Memo<StepId>,
    done: Done,
) -> impl IntoView {
    let steps = chapter.steps.len();
    let ready = move || {
        let ids = StepId::all()
            .into_iter()
            .filter(|id| id.chapter_number() == c);
        let ids = ids.map(|id| id.to_string());
        let ready = done.with(|d| ids.filter(|id| d.contains(id)).count());
        format!("{ready}/{steps}")
    };
    let current = move || (step.get().chapter_number() == c).then_some("true");
    view! {
        <li>
            <a href=format!("#{}-1", c + 1) aria-current=current>
                {chapter.title()}
                <small>{ready}</small>
            </a>
        </li>
    }
}

/// The 3D view of the step, with the name of the clicked part.
#[component]
fn Model(step: Memo<StepId>, nodes: RwSignal<Vec<Pieces>>) -> impl IntoView {
    let again = Trigger::new();
    let picked = RwSignal::new(None::<String>);
    Effect::new(move || {
        step.get();
        picked.set(None);
    });
    let shown = Signal::derive(move || {
        again.track();
        let now = step.get().step();
        Shown {
            stage: nodes.with(|n| stage(n, step.get())),
            view: now.view,
            through: now.through.clone(),
        }
    });
    let label = Signal::derive(move || {
        let now = step.get();
        format!("{}, step {}", now.chapter().title(), now.step_number() + 1)
    });

    view! {
        <section class="stage" aria-label="3D view">
            <Scene
                label=label
                shown=shown
                nodes=nodes
                on_pick=Callback::new(move |part: Option<String>| {
                    picked.set(part.map(|p| name_of(&p).to_owned()));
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
    }
}

/// The words of the step and the parts that come in with it.
#[component]
fn StepText(step: Memo<StepId>, nodes: RwSignal<Vec<Pieces>>) -> impl IntoView {
    let words = move || {
        let now = step.get();
        let section = data::GUIDE
            .iter()
            .find(|x| x.title == now.chapter().section);
        section.map(|section| {
            let intro = section.intro.iter().filter(|_| now.step_number() == 0);
            let steps = section.steps.get(now.step_number());
            if steps.is_none() {
                leptos::logging::warn!("docs/2-build.mdx has no text for the step {now}");
            }
            view! {
                {intro.map(|l| view! { <p class="intro"><Text line=l.as_str()/></p> }).collect_view()}
                {steps.map(|s| s.lines().map(|l| view! { <p><Text line=l/></p> }).collect_view())}
            }
        })
    };
    let list = move || {
        let coming = nodes.with(|n| stage(n, step.get())).coming;
        let fresh = nodes.with(|n| counted(n.iter().filter(|n| coming.contains_key(&n.name))));
        (!fresh.is_empty()).then(|| {
            let part = |p: Pieces| view! { <li><b>{p.count} "×"</b> " " {p.name}</li> };
            view! {
                <h2>"In this step"</h2>
                <ul class="parts">{fresh.into_iter().map(part).collect_view()}</ul>
            }
        })
    };

    view! {
        <p class="count">
            {move || {
                let now = step.get();
                let chapter = now.chapter();
                let number = now.step_number() + 1;
                format!("{}, step {number} of {}", chapter.title(), chapter.steps.len())
            }}
        </p>
        {words}
        {list}
    }
}

#[component]
fn Tick(step: Memo<StepId>, done: Done) -> impl IntoView {
    let is_done = move || done.with(|d| d.contains(&step.get().to_string()));
    view! {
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
    }
}

#[component]
fn Pager(reading: Reading) -> impl IntoView {
    view! {
        <div class="pager">
            <button
                type="button"
                class="button"
                disabled=move || reading.at.get() == 0
                on:click=move |_| reading.back()
            >
                "Back"
            </button>
            <button
                type="button"
                class="button main"
                disabled=move || reading.at.get() == reading.last()
                on:click=move |_| reading.on()
            >
                "Next step"
            </button>
        </div>
    }
}
