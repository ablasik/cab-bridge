//! The desk of the reader: what it looks like, what to buy, what it costs.

use leptos::either::Either;
use leptos::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use crate::bom::{
    Cables, Choices, Group, Options, Row, VAT, Weight, cost, csv, pln, printing, rows,
};
use crate::data::{GITHUB, PARTS, SLICES, TABLES, USD, USD_DATE};
use crate::names::Pieces;
use crate::remembered::remembered;
use crate::saved::Desk;
use crate::scene::Scene;
use crate::steps::Stage;
use crate::view::Shown;

struct Plate {
    id: &'static str,
    name: &'static str,
    feel: &'static str,
    note: &'static str,
}

/// The drive levers whose plate is drawn, see docs/6-design.mdx.
const PLATES: [Plate; 5] = [
    Plate {
        id: "N1",
        name: "Impuls",
        feel: "S1",
        note: "Emergency brake at the end of the travel. ",
    },
    Plate {
        id: "N2",
        name: "Dragon 2",
        feel: "S6",
        note: "No emergency brake on this lever, the brake lever has it. ",
    },
    Plate {
        id: "N3",
        name: "Pendolino ED250",
        feel: "S7",
        note: "",
    },
    Plate {
        id: "N4",
        name: "Elf EN76, EN96",
        feel: "S8",
        note: "Emergency brake at the end of the travel. ",
    },
    Plate {
        id: "N5",
        name: "Traxx E186",
        feel: "S5",
        note: "",
    },
];

/// The number of desks that was typed in.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 1 to 20"
)]
fn desks(v: Option<f64>) -> u32 {
    v.unwrap_or(1.0).round().clamp(1.0, 20.0) as u32
}

/// One of the values to choose from.
struct Item<T> {
    value: T,
    name: &'static str,
    note: String,
}

fn item<T>(value: T, name: &'static str, note: impl Into<String>) -> Item<T> {
    Item {
        value,
        name,
        note: note.into(),
    }
}

/// One choice out of a few.
#[component]
fn Choice<T: Copy + PartialEq + Send + Sync + 'static>(
    title: &'static str,
    #[prop(into)] value: Signal<T>,
    options: Vec<Item<T>>,
    #[prop(into)] choose: Callback<T>,
) -> impl IntoView {
    let option = move |Item {
                           value: v,
                           name,
                           note,
                       }: Item<T>| {
        view! {
            <label class="choice">
                <input
                    type="radio"
                    name=title
                    prop:checked=move || value.get() == v
                    on:change=move |_| choose.run(v)
                />
                <span>{name} {(!note.is_empty()).then(|| view! { <small>{note}</small> })}</span>
            </label>
        }
    };
    view! {
        <fieldset>
            <legend>{title}</legend>
            {options.into_iter().map(option).collect_view()}
        </fieldset>
    }
}

/// A number that counts when the field is left. Anything else than a number from `min` on is put back.
#[component]
fn Number(
    #[prop(into)] value: Signal<Option<f64>>,
    #[prop(into)] set: Callback<Option<f64>>,
    #[prop(default = 0.0)] min: f64,
    #[prop(default = "any")] step: &'static str,
    #[prop(optional)] placeholder: &'static str,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let shown = move || value.get().map_or(String::new(), |v| v.to_string());
    view! {
        <input
            type="number"
            min=min
            step=step
            placeholder=placeholder
            aria-label=label
            prop:value=shown
            on:change:target=move |e| {
                let typed = e.target().value();
                match typed.parse::<f64>() {
                    Ok(v) if v.is_finite() && v >= min => set.run(Some(v)),
                    Err(_) if typed.is_empty() => set.run(None),
                    _ => {}
                }
                e.target().set_value(&value.get_untracked().map_or(String::new(), |v| v.to_string()));
            }
        />
    }
}

#[component]
pub fn Configurator() -> impl IntoView {
    let saved = remembered::<Desk>("desk");
    // A plate that is not there any more must not stop the page.
    if saved.with_untracked(|s| s.plate >= PLATES.len()) {
        saved.update(|s| s.plate = 0);
    }
    let options = Memo::new(move |_| saved.with(|s| s.options.clone()));
    let usd = Memo::new(move |_| saved.with(|s| s.usd));
    let plate = Memo::new(move |_| saved.with(|s| s.plate));
    let choices = Memo::new(move |_| saved.with(|s| s.choices.clone()));
    let list = Memo::new(move |_| options.with(|o| rows(&TABLES, &PARTS, &SLICES, usd.get(), o)));
    let sum = move || list.with(|l| choices.with(|c| cost(l, c)));
    let table = move || list.with(|l| choices.with(|c| csv(l, c)));
    let copied = RwSignal::new(false);
    let nodes = RwSignal::new(Vec::<Pieces>::new());
    let ballast = Memo::new(move |_| options.with(|o| o.ballast));

    let shown = Signal::derive(move || {
        let (own, ballast) = (PLATES[plate.get()].id, ballast.get());
        // The plates of the five drive levers lie on each other in the model.
        let spare = |name: &str| {
            let (_, rest) = name.rsplit_once("Panel N")?;
            let plate = rest.split_once(' ')?.0;
            PLATES.iter().map(|p| &p.id[1..]).find(|id| *id == plate)
        };
        let stands = |name: &&String| match spare(name) {
            Some(plate) => plate == &own[1..],
            None => ballast || !name.contains("Ballast"),
        };
        let standing = nodes.with(|n| n.iter().map(|n| &n.name).filter(stands).cloned().collect());
        Shown {
            stage: Stage {
                standing,
                ..Default::default()
            },
            view: None,
            through: regex_lite::Regex::new("Control housing")
                .ok()
                .filter(|_| ballast),
        }
    });
    let copy = move |_| {
        let text = table();
        spawn_local(async move {
            let written = JsFuture::from(window().navigator().clipboard().write_text(&text)).await;
            if written.is_ok() {
                copied.set(true);
                set_timeout(move || copied.set(false), std::time::Duration::from_secs(2));
            }
        });
    };
    // The mark at the start tells Excel that the file is UTF-8.
    let file = move || {
        let text = js_sys::encode_uri_component(&table());
        format!("data:text/csv;charset=utf-8,%EF%BB%BF{text}")
    };
    let note = move || {
        let p = &PLATES[plate.get()];
        let drawn = view! {
            " " <strong>{format!("There is no print file for plate {} yet.", p.id)}</strong> " It is drawn in "
            <a href=format!("{GITHUB}/blob/master/hardware/platform/dragonbridge-desk-public.sc")>
                "the model of the desk"
            </a> "."
        };
        view! {
            {p.note}
            "The feel comes from the motor, so it can be changed later in the settings."
            {(p.id != "N1").then_some(drawn)}
        }
    };
    let warning = move || {
        let open = sum().open;
        let (parts, are) = if open == 1 {
            ("part has", "is")
        } else {
            ("parts have", "are")
        };
        (open > 0).then(|| {
            view! {
                <p class="warn">
                    {format!("{open} {parts} no price yet and {are} not in this sum. ")}
                    "Type the prices you find into the list below."
                </p>
            }
        })
    };
    let bars = move || {
        let groups = sum().groups;
        let highest = groups.iter().copied().fold(1.0, f64::max);
        let bar = |(g, n): (Group, f64)| {
            view! {
                <div>
                    <span>{g.name()}</span>
                    <i style:width=format!("{}%", n / highest * 100.0)></i>
                    <b>{pln(n)}</b>
                </div>
            }
        };
        Group::ALL.into_iter().zip(groups).map(bar).collect_view()
    };
    let prints = move || {
        let p = options.with(|o| printing(&SLICES, o));
        let kilos = |w: &Weight| format!("{:.2} kg of {}", w.grams / 1000.0, w.material.name());
        let kilos: Vec<_> = p.weights.iter().map(kilos).collect();
        let hours = (f64::from(p.minutes) / 60.0).round();
        format!(
            "Printing takes {hours} hours and {}, without supports.",
            kilos.join("; ")
        )
    };
    let body = move |g: Group| {
        let of_group = move || {
            let all = list.get();
            all.into_iter().filter(|r| r.group == g).collect::<Vec<_>>()
        };
        let key = |r: &Row| format!("{} {} {} {:?}", r.id(), r.need, r.buy, r.price);
        view! {
            <tbody>
                <tr class="group"><th colspan="6" scope="rowgroup">{g.name()}</th></tr>
                <For each=of_group key=key let:row>
                    <PartRow row=row saved=saved choices=choices/>
                </For>
            </tbody>
        }
    };
    let option =
        move |change: fn(&mut Options, bool), v| saved.update(|s| change(&mut s.options, v));

    view! {
        <header class="band">
            <h1>"Your desk and what it costs"</h1>
            <p>"Two lever modules with the control module between them. Choose, and the parts list follows."</p>
        </header>
        <div class="bench">
            <section class="stage" aria-label="Preview">
                <Scene
                    whole=true
                    label=Signal::derive(move || {
                        format!("Desk with the drive lever of the {}", PLATES[plate.get()].name)
                    })
                    shown=shown
                    nodes=nodes
                />
            </section>
            <form on:submit=|e| e.prevent_default()>
                <Choice
                    title="Drive lever"
                    value=plate
                    options=PLATES.iter().enumerate()
                        .map(|(i, p)| item(i, p.name, format!("Plate {}, feel {}", p.id, p.feel)))
                        .collect()
                    choose=move |i| saved.update(|s| s.plate = i)
                />
                <p class="note">{note}</p>
                <Choice
                    title="Connection to the computer"
                    value=Signal::derive(move || options.with(|o| o.wifi))
                    options=vec![item(true, "USB and Wi-Fi", "Pico 2 W"), item(false, "USB only", "Pico 2")]
                    choose=move |v| option(|o, v| o.wifi = v, v)
                />
                <Choice
                    title="Cables"
                    value=Signal::derive(move || options.with(|o| o.cables))
                    options=vec![
                        item(Cables::Made, "Made to order", "No crimping"),
                        item(Cables::Own, "Crimp them yourself", "Needs the tool for JST PH and XH"),
                    ]
                    choose=move |v| saved.update(|s| s.options.cables = v)
                />
                <Choice
                    title="Weight inside the control module"
                    value=ballast
                    options=vec![
                        item(false, "None", ""),
                        item(true, "Ballast box", "Only if the desk slides on your table"),
                    ]
                    choose=move |v| option(|o, v| o.ballast = v, v)
                />
                <label class="field">
                    "Number of desks"
                    <Number
                        min=1.0
                        step="1"
                        value=Signal::derive(move || options.with(|o| Some(f64::from(o.desks))))
                        set={move |v: Option<f64>| {
                            let desks = desks(v);
                            saved.update(|s| s.options.desks = desks);
                        }}
                    />
                </label>
            </form>
        </div>
        <section class="costs">
            <div class="sum">
                <p>
                    {move || if sum().open > 0 { "So far" } else { "Together" }}
                    {move || if choices.with(|c| c.vat) { ", with VAT" } else { ", without VAT" }}
                </p>
                <strong class="total">{move || pln(sum().total)}</strong>
                {warning}
            </div>
            <div class="bars">{bars}</div>
            <div class="fields">
                <label class="field">
                    "Dollar in PLN"
                    <Number
                        value=Signal::derive(move || Some(usd.get()))
                        set={move |v: Option<f64>| saved.update(|s| s.usd = v.unwrap_or(USD))}
                    />
                </label>
                <label class="field">
                    "Shipping of all other shops, PLN"
                    <Number
                        value=Signal::derive(move || Some(choices.with(|c| c.shipping)))
                        set={move |v: Option<f64>| saved.update(|s| s.choices.shipping = v.unwrap_or(0.0))}
                    />
                </label>
                <label class="tick">
                    <input
                        type="checkbox"
                        prop:checked=move || choices.with(|c| c.vat)
                        on:change:target=move |e| saved.update(|s| s.choices.vat = e.target().checked())
                    />
                    {format!("Add {} % VAT", VAT * 100.0)}
                </label>
            </div>
            <p class="note">
                {format!(
                    "Prices of the shops were last looked up on {}, the boards on {}. Dollar: average rate of the \
                     National Bank of Poland of {USD_DATE}. The smallest order of boards is enough for two desks. ",
                    PARTS.seen, PARTS.offer.date,
                )}
                {prints}
            </p>
        </section>
        <section class="list">
            <div class="head">
                <h2>"Parts list"</h2>
                <button type="button" class="button" on:click=copy>
                    {move || if copied.get() { "Copied" } else { "Copy" }}
                </button>
                <a class="button" download="dragonbridge-parts.csv" href=file>"Download CSV"</a>
                <button type="button" class="button" on:click=move |_| saved.set(Desk::default())>
                    "Start over"
                </button>
            </div>
            <div class="table">
                <table>
                    <thead>
                        <tr>
                            <th>"At home"</th><th>"Part"</th><th>"Buy"</th><th>"Shop"</th>
                            <th>"PLN net each"</th><th>"PLN net"</th>
                        </tr>
                    </thead>
                    {Group::ALL.map(body).collect_view()}
                </table>
            </div>
        </section>
    }
}

#[component]
fn PartRow(row: Row, saved: RwSignal<Desk>, choices: Memo<Choices>) -> impl IntoView {
    let id = StoredValue::new(row.id());
    let have = move || id.with_value(|id| choices.with(|c| c.has(id)));
    let typed = move || id.with_value(|id| choices.with(|c| c.prices.get(id).copied()));
    let price = move || typed().or(row.price);
    let class = move || match price() {
        _ if have() => "have",
        None => "open",
        Some(_) => "",
    };
    let each = match row.price {
        Some(price) => Either::Left(format!("{price:.2}")),
        None => Either::Right(view! {
            <Number
                step="0.01"
                placeholder="price"
                label=format!("Price of {}", row.part)
                value=Signal::derive(typed)
                set={move |v: Option<f64>| saved.update(|s| {
                    match v {
                        Some(v) => s.choices.prices.insert(id.get_value(), v),
                        None => s.choices.prices.remove(&id.get_value()),
                    };
                })}
            />
        }),
    };
    let total = move || price().map_or("open".into(), |p| format!("{:.2}", p * f64::from(row.buy)));
    let shop = if row.shop.is_empty() {
        "any".into()
    } else {
        row.shop
    };
    view! {
        <tr class=class>
            <td data-l="At home">
                <input
                    type="checkbox"
                    aria-label=format!("I have: {}", row.part)
                    prop:checked=have
                    on:change:target=move |e| {
                        let has = e.target().checked();
                        saved.update(|s| {
                            let id = id.get_value();
                            s.choices.have.retain(|h| *h != id);
                            if has { s.choices.have.push(id); }
                        });
                    }
                />
            </td>
            <td data-l="Part">{row.part.clone()} <small>{row.order}</small></td>
            <td data-l="Buy">
                {format!("{} {}", row.buy, row.unit)}
                {(row.buy > row.need).then(|| view! { <small>{format!("needs {}", row.need)}</small> })}
            </td>
            <td data-l="Shop">{shop}</td>
            <td data-l="PLN net each">{each}</td>
            <td data-l="PLN net">{total}</td>
        </tr>
    }
}
