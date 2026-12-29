//! State that is still there at the next visit. Without storage it lasts as long as the page.

use leptos::prelude::*;
use serde::{Serialize, de::DeserializeOwned};

pub fn remembered<T>(key: &'static str) -> RwSignal<T>
where
    T: Default + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    let storage = || window().local_storage().ok().flatten();
    let name = format!("dragonbridge-{key}");
    let saved = storage().and_then(|s| s.get_item(&name).ok().flatten());
    let value = saved.and_then(|json| serde_json::from_str(&json).ok());
    let signal = RwSignal::new(value.unwrap_or_default());
    Effect::new(move || {
        let json = signal.with(serde_json::to_string);
        if let (Some(storage), Ok(json)) = (storage(), json) {
            // A private window or a full store: the page works without it.
            let _ = storage.set_item(&name, &json);
        }
    });
    signal
}
