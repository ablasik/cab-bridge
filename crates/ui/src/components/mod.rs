//! Every component of the window, in one place. A page puts them together and draws only what no other page has.
//!
//! | file | what is in it |
//! | --- | --- |
//! | `controls` | buttons, icons, lists that fold out, sliders, switches, fields, tabs |
//! | `typography` | titles, headings, notes |
//! | `layout` | the margin, panels, lines, frames |
//! | `rows` | rows that lead somewhere, settings, warnings |
//! | `knob` | a round knob to turn and to press |
//! | `form` | fields of a form, entries of a list that open |
//! | `dialog`, `notice` | questions and messages over the window |

mod controls;
mod dialog;
pub mod form;
mod knob;
mod layout;
mod notice;
mod rows;
mod typography;

pub use controls::*;
pub use dialog::*;
pub use knob::{Touched, knob};
pub use layout::*;
pub use notice::{Message, Mood, Pressed, notice};
pub use rows::*;
pub use typography::*;
