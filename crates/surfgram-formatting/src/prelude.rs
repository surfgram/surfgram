//! Common formatting imports.
//!
//! ```
//! use surfgram_formatting::prelude::*;
//!
//! let html = Html::new().bold("Hi").build();
//! let markdown = Markdown::new().bold("Hi").build();
//! let entities = Entities::new().bold("Hi");
//! let _ = (html, markdown, entities);
//! ```

pub use crate::entities::{Entities, Entity, EntityKind};
pub use crate::escape;
pub use crate::html::Html;
pub use crate::markdown::{Markdown, MarkdownV2};
