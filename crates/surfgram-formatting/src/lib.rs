//! Formatting helpers for surfgram.
//!
//! This crate knows nothing about Bot API methods or networking. It only
//! builds the values those methods accept:
//!
//! * [`html`] — HTML text for `parse_mode = HTML` and rich messages;
//! * [`markdown`] — MarkdownV2 text for `parse_mode = MarkdownV2`;
//! * [`entities`] — UTF-16 entity spans for the `entities` parameter;
//! * [`escape`] — the low-level escaping helpers used by the builders.
//!
//! Every builder is a value: methods consume `self` and return `Self`, so a
//! whole message can be written as one expression and finished with
//! [`build`](html::Html::build).
//!
//! ```
//! use surfgram_formatting::prelude::*;
//!
//! let html = Html::new()
//!     .text("Hello, ")
//!     .bold("world")
//!     .text("!")
//!     .build();
//!
//! assert_eq!(html, "Hello, <b>world</b>!");
//! ```
//!
//! # Integration with `surfgram`
//!
//! The builders return plain `String`s, so they plug into any method parameter
//! that takes text. `surfgram` additionally implements
//! `From<Html> for InputRichMessage` and
//! `From<Entity> for InputMessageEntity`, which makes the values usable with
//! rich messages and entity parameters directly.

pub mod entities;
pub mod escape;
pub mod html;
pub mod markdown;
pub mod prelude;

pub use entities::{Entities, Entity, EntityKind};
pub use html::Html;
pub use markdown::{Markdown, MarkdownV2};
