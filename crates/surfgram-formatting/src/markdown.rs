//! A fluent builder for Telegram MarkdownV2.
//!
//! MarkdownV2 requires a lot of characters to be escaped and getting it wrong
//! makes Telegram reject the whole message. The builder does that for you:
//! every plain string is escaped, while markup you build with [`Markdown`] is
//! inserted as-is.
//!
//! ```
//! use surfgram_formatting::prelude::*;
//!
//! let markdown = Markdown::new()
//!     .text("Hello, ")
//!     .bold("world")
//!     .text("! Price: ")
//!     .bold("$4.99")
//!     .build();
//!
//! assert_eq!(markdown, "Hello, *world*\\! Price: *$4\\.99*");
//! ```
//!
//! Telegram's MarkdownV2 has no headings or lists. For rich messages build
//! HTML with [`Html`](crate::html::Html) or use `InputRichBlock`s directly.

use crate::escape;
use std::fmt;

/// Content accepted by the [`Markdown`] builder.
///
/// Plain strings are escaped, while an already built [`Markdown`] value is
/// inserted verbatim.
pub trait Render {
    /// Appends `self` to `out`.
    fn render(self, out: &mut String);
}

impl Render for &str {
    fn render(self, out: &mut String) {
        escape::markdown_v2_into(out, self);
    }
}

impl Render for String {
    fn render(self, out: &mut String) {
        escape::markdown_v2_into(out, &self);
    }
}

impl Render for &String {
    fn render(self, out: &mut String) {
        escape::markdown_v2_into(out, self);
    }
}

impl Render for char {
    fn render(self, out: &mut String) {
        let mut buf = [0; 4];
        escape::markdown_v2_into(out, self.encode_utf8(&mut buf));
    }
}

impl Render for Markdown {
    fn render(self, out: &mut String) {
        out.push_str(&self.out);
    }
}

impl Render for &Markdown {
    fn render(self, out: &mut String) {
        out.push_str(&self.out);
    }
}

/// A fluent MarkdownV2 builder.
///
/// All methods consume and return the builder, so calls chain naturally. Call
/// [`build`](Self::build) to get the finished `String` and pass it as the
/// message text with `parse_mode = MarkdownV2`.
#[must_use = "call `.build()` to get the resulting MarkdownV2 text"]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Markdown {
    out: String,
}

/// Alias that makes the target dialect obvious at call sites.
pub type MarkdownV2 = Markdown;

impl Markdown {
    /// Creates an empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a builder with room for `capacity` bytes.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            out: String::with_capacity(capacity),
        }
    }

    /// Appends content, escaping plain strings.
    ///
    /// [`Markdown`] values are inserted as-is, so formatting can be nested:
    ///
    /// ```
    /// use surfgram_formatting::prelude::*;
    ///
    /// let name = Markdown::new().italic("Surfgram");
    /// let text = Markdown::new().bold(name).build();
    /// assert_eq!(text, "*_Surfgram_*");
    /// ```
    pub fn text(mut self, content: impl Render) -> Self {
        content.render(&mut self.out);
        self
    }

    /// Appends trusted MarkdownV2 without escaping it.
    ///
    /// Only use this with markup you control; pass user input to
    /// [`text`](Self::text) instead.
    pub fn raw(mut self, markdown: impl AsRef<str>) -> Self {
        self.out.push_str(markdown.as_ref());
        self
    }

    /// Appends an already built [`Markdown`] value.
    pub fn push(mut self, markdown: Markdown) -> Self {
        self.out.push_str(&markdown.out);
        self
    }

    /// Appends a newline.
    pub fn line(mut self) -> Self {
        self.out.push('\n');
        self
    }

    /// Appends an empty line.
    pub fn blank_line(mut self) -> Self {
        self.out.push_str("\n\n");
        self
    }

    /// Appends `*content*`.
    pub fn bold(self, content: impl Render) -> Self {
        self.wrap("*", content, "*")
    }

    /// Appends `_content_`.
    pub fn italic(self, content: impl Render) -> Self {
        self.wrap("_", content, "_")
    }

    /// Appends `__content__`.
    pub fn underline(self, content: impl Render) -> Self {
        self.wrap("__", content, "__")
    }

    /// Appends `~content~`.
    pub fn strikethrough(self, content: impl Render) -> Self {
        self.wrap("~", content, "~")
    }

    /// Appends `||content||`.
    pub fn spoiler(self, content: impl Render) -> Self {
        self.wrap("||", content, "||")
    }

    /// Appends `` `content` ``.
    ///
    /// Unlike [`text`](Self::text), the content is escaped as code: only
    /// backticks and backslashes are special there.
    pub fn code(self, code: impl AsRef<str>) -> Self {
        let mut out = self.out;
        out.push('`');
        escape::markdown_v2_code_into(&mut out, code.as_ref());
        out.push('`');
        Self { out }
    }

    /// Appends a code block.
    pub fn pre(self, code: impl AsRef<str>) -> Self {
        self.code_block(None, code.as_ref())
    }

    /// Appends a code block with a language hint.
    pub fn pre_language(self, language: impl AsRef<str>, code: impl AsRef<str>) -> Self {
        self.code_block(Some(language.as_ref()), code.as_ref())
    }

    /// Appends a link: `[text](url)`.
    pub fn link(self, text: impl Render, url: impl AsRef<str>) -> Self {
        let mut out = self.out;
        out.push('[');
        text.render(&mut out);
        out.push_str("](");
        escape::markdown_v2_url_into(&mut out, url.as_ref());
        out.push(')');
        Self { out }
    }

    /// Mentions a user by id: `[text](tg://user?id=…)`.
    pub fn mention(self, text: impl Render, user_id: i64) -> Self {
        let mut out = self.out;
        out.push('[');
        text.render(&mut out);
        out.push_str("](tg://user?id=");
        out.push_str(&user_id.to_string());
        out.push(')');
        Self { out }
    }

    /// Appends an inline custom emoji: `![fallback](tg://emoji?id=…)`.
    pub fn custom_emoji(self, emoji_id: impl AsRef<str>, fallback: impl Render) -> Self {
        let mut out = self.out;
        out.push_str("![");
        fallback.render(&mut out);
        out.push_str("](tg://emoji?id=");
        escape::markdown_v2_url_into(&mut out, emoji_id.as_ref());
        out.push(')');
        Self { out }
    }

    /// Appends a block quote, prefixing every line with `>`.
    pub fn blockquote(self, content: impl Render) -> Self {
        let mut inner = String::new();
        content.render(&mut inner);

        let mut out = self.out;
        for (index, line) in inner.split('\n').enumerate() {
            if index > 0 {
                out.push('\n');
            }
            if !line.is_empty() {
                out.push('>');
            }
            out.push_str(line);
        }
        Self { out }
    }

    /// Returns the built MarkdownV2 text.
    pub fn build(self) -> String {
        self.out
    }

    /// Returns the built text without consuming the builder.
    pub fn as_str(&self) -> &str {
        &self.out
    }

    /// Returns `true` if nothing has been written yet.
    pub fn is_empty(&self) -> bool {
        self.out.is_empty()
    }

    /// Returns the length of the built text in bytes.
    pub fn len(&self) -> usize {
        self.out.len()
    }

    fn wrap(mut self, open: &str, content: impl Render, close: &str) -> Self {
        self.out.push_str(open);
        content.render(&mut self.out);
        self.out.push_str(close);
        self
    }

    fn code_block(mut self, language: Option<&str>, code: &str) -> Self {
        self.out.push_str("```");
        if let Some(language) = language {
            self.out.push_str(language);
        }
        self.out.push('\n');
        escape::markdown_v2_code_into(&mut self.out, code);
        if !code.ends_with('\n') {
            self.out.push('\n');
        }
        self.out.push_str("```");
        self
    }
}

impl fmt::Display for Markdown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.out)
    }
}

impl AsRef<str> for Markdown {
    fn as_ref(&self) -> &str {
        &self.out
    }
}

impl From<Markdown> for String {
    fn from(markdown: Markdown) -> Self {
        markdown.out
    }
}

/// Escapes `text` and wraps it into a [`Markdown`] builder.
impl From<&str> for Markdown {
    fn from(text: &str) -> Self {
        Markdown::new().text(text)
    }
}

/// Escapes `text` and wraps it into a [`Markdown`] builder.
impl From<String> for Markdown {
    fn from(text: String) -> Self {
        Markdown::new().text(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_inline_markup() {
        let text = Markdown::new()
            .text("Hello, ")
            .bold("world")
            .text("!")
            .build();
        assert_eq!(text, "Hello, *world*\\!");
    }

    #[test]
    fn escapes_user_input() {
        let text = Markdown::new()
            .italic("a_b *c*")
            .link("x [y]", "https://e.com/a_(b)")
            .build();
        assert_eq!(text, "_a\\_b \\*c\\*_[x \\[y\\]](https://e.com/a_(b\\))");
    }

    #[test]
    fn nests_builders() {
        let inner = Markdown::new().italic("inner");
        let text = Markdown::new().bold(inner).build();
        assert_eq!(text, "*_inner_*");
    }

    #[test]
    fn builds_code() {
        assert_eq!(Markdown::new().code("a `b` _c_").build(), "`a \\`b\\` _c_`");
        assert_eq!(
            Markdown::new().pre_language("rust", "fn main() {}").build(),
            "```rust\nfn main() {}\n```"
        );
    }

    #[test]
    fn builds_blockquote() {
        let text = Markdown::new()
            .blockquote(Markdown::new().text("one\ntwo"))
            .build();
        assert_eq!(text, ">one\n>two");
    }

    #[test]
    fn builds_special_entities() {
        let text = Markdown::new()
            .mention("Tom", 42)
            .custom_emoji("5368324170671202286", "🙂")
            .build();
        assert_eq!(
            text,
            "[Tom](tg://user?id=42)![🙂](tg://emoji?id=5368324170671202286)"
        );
    }
}
