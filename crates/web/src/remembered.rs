//! State that is still there at the next visit. Without storage it lasts as long as the page.

use leptos::prelude::*;

use crate::saved::Saved;

pub fn remembered<T: Saved + Send + Sync + 'static>(key: &'static str) -> RwSignal<T> {
    let storage = || window().local_storage().ok().flatten();
    let name = format!("dragonbridge-{key}");
    let saved = storage().and_then(|s| s.get_item(&name).ok().flatten());
    let value = saved.as_deref().map(T::read);
    // Kept beside the new state, for a version that can read it.
    let unread = saved.filter(|_| matches!(value, Some(None)));
    let signal = RwSignal::new(value.flatten().unwrap_or_default());
    // Only a change is written: a visit alone replaces nothing.
    Effect::new(move |before: Option<()>| {
        let json = signal.with(serde_json::to_string);
        if before.is_none() {
            return;
        }
        if let (Some(storage), Ok(json)) = (storage(), json) {
            if let Some(unread) = &unread
                && !kept(&storage, &format!("{name}-unread"), unread)
            {
                return;
            }
            // A private window or a full store: the page works without it.
            if let Err(e) = storage.set_item(&name, &json) {
                leptos::logging::warn!("{name} is not kept: {e:?}");
            }
        }
    });
    signal
}

/// Whether `text` is under this name now. Another text there stays.
fn kept(storage: &web_sys::Storage, name: &str, text: &str) -> bool {
    match storage.get_item(name) {
        Ok(None) => storage.set_item(name, text).is_ok(),
        Ok(Some(there)) => there == text,
        Err(_) => false,
    }
}
