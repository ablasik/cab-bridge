//! What the website knows: the text of the guide, the parts with their prices, the steps of the 3D model. The two pages
//! that run in the browser are here too, crates/site writes all others.

#![cfg_attr(
    target_arch = "wasm32",
    expect(
        clippy::arc_with_non_send_sync,
        reason = "threers asks for an Arc, a page has one thread"
    )
)]
#![cfg_attr(
    target_arch = "wasm32",
    expect(
        clippy::same_name_method,
        reason = "leptos writes a builder for every component"
    )
)]

pub mod bom;
#[cfg(target_arch = "wasm32")]
mod configurator;
pub mod data;
#[cfg(target_arch = "wasm32")]
mod guide;
pub mod names;
#[cfg(target_arch = "wasm32")]
mod remembered;
pub mod saved;
#[cfg(target_arch = "wasm32")]
mod scene;
pub mod steps;
pub mod text;
#[cfg(target_arch = "wasm32")]
mod view;

/// Puts the page into its place: the element with the name of the page.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    use leptos::prelude::*;
    use wasm_bindgen::JsCast as _;

    console_error_panic_hook::set_once();
    let place = |id| {
        let found = document().get_element_by_id(id)?;
        found.set_inner_html("");
        found.dyn_into::<web_sys::HtmlElement>().ok()
    };
    if let Some(main) = place("guide") {
        mount_to(main, guide::Guide).forget();
    } else if let Some(main) = place("configurator") {
        mount_to(main, configurator::Configurator).forget();
    }
}
