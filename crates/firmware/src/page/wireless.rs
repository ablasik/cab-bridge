//! Wi-Fi works at once, without the save button.

use super::{Page, Way};
use crate::network::HOST;
use crate::wifi::{WifiNetwork, WifiProblem, WifiState, WifiView, bars};
use maud::{Html, html};

/// Whether the networks in range are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    /// Not while there is a connection.
    WhenNeeded,
    Always,
}

/// The field for a Wi-Fi password. What is typed stays in the browser: only the type of the field is swapped.
pub fn password_field(needed: bool, kind: &'static str) -> Html {
    html! { input name="pass" type=(kind) minlength="8" maxlength="63" autocomplete="off" required[needed]; }
}

fn signal(rssi: i32) -> Html {
    let strong = bars(rssi);
    html! {
        span .signal aria-hidden="true" {
            @for bar in 1..=4 { i class=[(bar <= strong).then_some("on")] {} }
        }
    }
}

impl Page<'_> {
    /// `keep` leaves the section in the browser as it is, with a password that is being typed.
    pub fn wifi(&self, list: List, keep: bool) -> Html {
        let Some(view) = &self.info.wifi else {
            return html! {};
        };
        let connected = matches!(view.state, WifiState::Connected { .. });
        // While the desk is searching the section asks again.
        let again = view.scanning.then_some(match list {
            List::WhenNeeded => "/wifi",
            List::Always => "/wifi?choose=1",
        });
        html! {
            section #wifi hx-target="#wifi" hx-swap="outerHTML" hx-preserve[keep] hx-get=[again] hx-trigger=[again.map(|_| "every 1s")] {
                h2 { "Wi-Fi" }
                (self.wifi_state(Way::Whole))
                @if connected && list == List::WhenNeeded { (self.key()) } @else { (self.networks(view)) }
            }
        }
    }

    fn networks(&self, view: &WifiView) -> Html {
        html! {
            @for network in &view.found { (self.network(view, network)) }
            @if view.found.is_empty() && !view.scanning { (self.hint("No network found.")) }
            details name="network" {
                summary { (self.t("Other network")) }
                form hx-post="/wifi/join" hx-swap="none" {
                    label {
                        (self.t("Network name"))
                        input type="text" name="ssid" maxlength="32" autocomplete="off" autocapitalize="off" required;
                    }
                    (self.password(false))
                }
            }
            (self.hint("Only 2.4 GHz networks are here, the Pico cannot use 5 GHz."))
            @if view.scanning {
                p .row { i .spin {} (self.t("Looking for networks")) }
            } @else {
                p { button type="button" hx-post="/wifi/scan" hx-target="#wifi" hx-swap="outerHTML" { (self.t("Search again")) } }
            }
        }
    }

    /// The password of the desk itself.
    fn key(&self) -> Html {
        html! {
            h3 { (self.t("Password of the desk")) }
            p { (self.t("Name")) ": " b { (HOST) } ", " (self.t("password")) ": " b { (self.saved.network.key) } }
            (self.hint("A browser on your Wi-Fi asks for both. DragonBridge learns the password by itself when the DATA cable is plugged in once."))
            p { button type="button" hx-post="/wifi/key" hx-target="#wifi" hx-swap="outerHTML" hx-confirm=(self.t("Make a new password? Every computer that uses Wi-Fi then needs the DATA cable once more.")) { (self.t("New password")) } }
        }
    }

    fn password(&self, needed: bool) -> Html {
        html! {
            label { (self.t("Password")) (password_field(needed, "password")) }
            div .row {
                button .main { (self.t("Connect")) }
                label .check {
                    input type="checkbox" name="show" value="1" hx-get={ "/wifi/password?needed=" (u8::from(needed)) } hx-target="previous [name=pass]" hx-swap="outerMorph";
                    " " (self.t("Show the password"))
                }
            }
        }
    }

    /// One line of the list. It opens to ask for the password.
    fn network(&self, view: &WifiView, network: &WifiNetwork) -> Html {
        const LOCK: &str = r#"<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>"#;
        let wrong = view.failed.as_ref().is_some_and(|failed| {
            failed.problem == WifiProblem::WrongPassword && failed.name == network.name
        });
        let joined = matches!(view.state, WifiState::Connected { .. }) && view.name == network.name;
        html! {
            details name="network" open[wrong && view.state != WifiState::Joining] {
                summary {
                    (signal(network.rssi))
                    span .name { (network.name) }
                    @if joined { span .ok { (self.t("Connected")) } }
                    @if network.open { span .hint { (self.t("no password")) } } @else { svg viewBox="0 0 24 24" aria-hidden="true" { (Html::from_already_escaped_const(LOCK)) } }
                }
                form hx-post="/wifi/join" hx-swap="none" {
                    input type="hidden" name="ssid" value=(network.name);
                    @if network.open {
                        div .row {
                            button .main { (self.t("Connect")) }
                            span .hint { (self.t("This network has no password.")) }
                        }
                    } @else { (self.password(true)) }
                }
            }
        }
    }

    /// One sentence: connected, connecting, or what went wrong and what to do.
    pub(super) fn wifi_state(&self, way: Way) -> Html {
        let Some(view) = &self.info.wifi else {
            return html! {};
        };
        html! {
            div #wifistate hx-swap-oob=[way.swap()] role="status" {
                @match (&view.state, &view.failed) {
                    (WifiState::Joining, _) => p .row { i .spin {} (self.t("Connecting to")) " " b { (view.name) } },
                    (WifiState::Connected { address, rssi }, _) => { (self.connected(view, address, *rssi)) }
                    (WifiState::Off, Some(failed)) => {
                        @let text = match failed.problem {
                            WifiProblem::WrongPassword => "Wrong password for",
                            WifiProblem::NotFound => "Not in range:",
                            WifiProblem::NoAnswer => "No answer, check the password of",
                        };
                        p .bad { (self.t(text)) " " b { (failed.name) } }
                    }
                    (WifiState::Off, None) => {
                        @if view.name.is_empty() {
                            (self.hint("Choose your network to use the desk without a cable to the computer."))
                        } @else { (self.hint("Not connected, the desk keeps trying.")) }
                    }
                }
            }
        }
    }

    fn connected(&self, view: &WifiView, address: &str, rssi: i32) -> Html {
        html! {
            p .row {
                (signal(rssi))
                span .ok { (self.t("Connected to")) " " b { (view.name) } }
                " " span .hint.num { (address) }
            }
            @if view.setup {
                p .warn { (self.t("Done. Connect this phone to the same network and open http://dragonbridge.local. The desk now ends its own network.")) }
            } @else {
                (self.hint("This page is now also at http://dragonbridge.local, and DragonBridge can connect without a cable."))
                p .row {
                    button type="button" hx-get="/wifi?choose=1" hx-target="#wifi" hx-swap="outerHTML" { (self.t("Change the network")) }
                    button type="button" hx-post="/wifi/forget" hx-target="#wifi" hx-swap="outerHTML" hx-confirm=(self.t("Forget this network? DragonBridge then needs the cable.")) { (self.t("Forget")) }
                }
            }
        }
    }
}
