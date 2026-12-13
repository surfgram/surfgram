//! A fluent builder for Telegram HTML.
//!
//! The builder escapes every plain string, so untrusted user input can be
//! passed to [`Html::text`] and friends without any manual escaping. Markup
//! built by another [`Html`] is inserted as-is, which makes nesting trivial:
//!
//! ```
//! use surfgram_formatting::prelude::*;
//!
//! let user = "Tom & Jerry";
//! let html = Html::new()
//!     .text("Hi, ")
//!     .bold(user)
//!     .text("! Read ")
//!     .link("the docs", "https://core.telegram.org/bots/api?a=1&b=2")
//!     .text(".")
//!     .build();
//!
//! assert_eq!(
//!     html,
//!     "Hi, <b>Tom &amp; Jerry</b>! Read \
//!      <a href=\"https://core.telegram.org/bots/api?a=1&amp;b=2\">the docs</a>."
//! );
//! ```
//!
//! Besides the inline tags of regular messages the builder also knows the
//! structural tags of [rich messages]: headings, lists, details and so on.
//! They are only meaningful for rich messages, but producing them is harmless.
//!
//! [rich messages]: https://core.telegram.org/bots/api#inputrichmessage

use crate::escape;
use std::fmt;

/// Content accepted by the [`Html`] builder.
///
/// Plain strings are escaped, while an already built [`Html`] value is
/// inserted verbatim. Implement this trait to make a custom type renderable.
pub trait Render {
    /// Appends `self` to `out`.
    fn render(self, out: &mut String);
}

impl Render for &str {
    fn render(self, out: &mut String) {
        escape::html_into(out, self);
    }
}

impl Render for String {
    fn render(self, out: &mut String) {
        escape::html_into(out, &self);
    }
}

impl Render for &String {
    fn render(self, out: &mut String) {
        escape::html_into(out, self);
    }
}

impl Render for char {
    fn render(self, out: &mut String) {
        let mut buf = [0; 4];
        escape::html_into(out, self.encode_utf8(&mut buf));
    }
}

impl Render for Html {
    fn render(self, out: &mut String) {
        out.push_str(&self.out);
    }
}

impl Render for &Html {
    fn render(self, out: &mut String) {
        out.push_str(&self.out);
    }
}

/// A fluent HTML builder.
///
/// All methods consume and return the builder, so calls chain naturally. Call
/// [`build`](Self::build) to get the finished `String`.
#[must_use = "call `.build()` to get the resulting HTML"]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Html {
    out: String,
}

impl Html {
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
    /// [`Html`] values are inserted as-is, so formatting can be nested:
    ///
    /// ```
    /// use surfgram_formatting::prelude::*;
    ///
    /// let name = Html::new().italic("Surfgram");
    /// let html = Html::new().bold(name).build();
    /// assert_eq!(html, "<b><i>Surfgram</i></b>");
    /// ```
    pub fn text(mut self, content: impl Render) -> Self {
        content.render(&mut self.out);
        self
    }

    /// Appends trusted HTML without escaping it.
    ///
    /// Only use this with markup you control; pass user input to
    /// [`text`](Self::text) instead.
    pub fn raw(mut self, html: impl AsRef<str>) -> Self {
        self.out.push_str(html.as_ref());
        self
    }

    /// Appends an already built [`Html`] value.
    pub fn push(mut self, html: Html) -> Self {
        self.out.push_str(&html.out);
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

    /// Appends `<b>content</b>`.
    pub fn bold(self, content: impl Render) -> Self {
        self.wrap("<b>", content, "</b>")
    }

    /// Appends `<i>content</i>`.
    pub fn italic(self, content: impl Render) -> Self {
        self.wrap("<i>", content, "</i>")
    }

    /// Appends `<u>content</u>`.
    pub fn underline(self, content: impl Render) -> Self {
        self.wrap("<u>", content, "</u>")
    }

    /// Appends `<s>content</s>`.
    pub fn strikethrough(self, content: impl Render) -> Self {
        self.wrap("<s>", content, "</s>")
    }

    /// Appends `<tg-spoiler>content</tg-spoiler>`.
    pub fn spoiler(self, content: impl Render) -> Self {
        self.wrap("<tg-spoiler>", content, "</tg-spoiler>")
    }

    /// Appends `<sub>content</sub>`.
    pub fn subscript(self, content: impl Render) -> Self {
        self.wrap("<sub>", content, "</sub>")
    }

    /// Appends `<sup>content</sup>`.
    pub fn superscript(self, content: impl Render) -> Self {
        self.wrap("<sup>", content, "</sup>")
    }

    /// Appends `<mark>content</mark>`.
    pub fn marked(self, content: impl Render) -> Self {
        self.wrap("<mark>", content, "</mark>")
    }

    /// Appends `<code>content</code>`.
    pub fn code(self, content: impl Render) -> Self {
        self.wrap("<code>", content, "</code>")
    }

    /// Appends `<pre>content</pre>`.
    pub fn pre(self, content: impl Render) -> Self {
        self.wrap("<pre>", content, "</pre>")
    }

    /// Appends `<pre><code class="language-…">content</code></pre>`.
    pub fn pre_language(self, language: impl AsRef<str>, content: impl Render) -> Self {
        let mut out = self.out;
        out.push_str("<pre><code class=\"language-");
        escape::html_attr_into(&mut out, language.as_ref());
        out.push_str("\">");
        content.render(&mut out);
        out.push_str("</code></pre>");
        Self { out }
    }

    /// Appends a link: `<a href="url">text</a>`.
    pub fn link(self, text: impl Render, url: impl AsRef<str>) -> Self {
        let mut out = self.out;
        out.push_str("<a href=\"");
        escape::html_attr_into(&mut out, url.as_ref());
        out.push_str("\">");
        text.render(&mut out);
        out.push_str("</a>");
        Self { out }
    }

    /// Mentions a user by id: `<a href="tg://user?id=…">text</a>`.
    pub fn mention(self, text: impl Render, user_id: i64) -> Self {
        let mut out = self.out;
        out.push_str("<a href=\"tg://user?id=");
        out.push_str(&user_id.to_string());
        out.push_str("\">");
        text.render(&mut out);
        out.push_str("</a>");
        Self { out }
    }

    /// Appends an inline custom emoji: `<tg-emoji emoji-id="…">fallback</tg-emoji>`.
    ///
    /// `fallback` is shown by clients that cannot render the emoji.
    pub fn custom_emoji(self, emoji_id: impl AsRef<str>, fallback: impl Render) -> Self {
        let mut out = self.out;
        out.push_str("<tg-emoji emoji-id=\"");
        escape::html_attr_into(&mut out, emoji_id.as_ref());
        out.push_str("\">");
        fallback.render(&mut out);
        out.push_str("</tg-emoji>");
        Self { out }
    }

    /// Appends `<blockquote>content</blockquote>`.
    pub fn blockquote(self, content: impl Render) -> Self {
        self.wrap("<blockquote>", content, "</blockquote>")
    }

    /// Appends an expandable block quote.
    pub fn expandable_blockquote(self, content: impl Render) -> Self {
        self.wrap("<blockquote expandable>", content, "</blockquote>")
    }

    /// Appends a heading `<h1>`–`<h6>`.
    ///
    /// `level` is clamped to `1..=6`. Headings are part of rich messages.
    pub fn heading(self, level: u8, content: impl Render) -> Self {
        let level = level.clamp(1, 6);
        let mut out = self.out;
        out.push_str("<h");
        out.push(char::from(b'0' + level));
        out.push('>');
        content.render(&mut out);
        out.push_str("</h");
        out.push(char::from(b'0' + level));
        out.push('>');
        Self { out }
    }

    /// Appends a paragraph `<p>content</p>`.
    pub fn paragraph(self, content: impl Render) -> Self {
        self.wrap("<p>", content, "</p>")
    }

    /// Appends a footer `<footer>content</footer>`.
    pub fn footer(self, content: impl Render) -> Self {
        self.wrap("<footer>", content, "</footer>")
    }

    /// Appends a divider `<hr/>`.
    pub fn divider(mut self) -> Self {
        self.out.push_str("<hr/>");
        self
    }

    /// Appends a named anchor: `<a name="…"></a>`.
    pub fn anchor(mut self, name: impl AsRef<str>) -> Self {
        self.out.push_str("<a name=\"");
        escape::html_attr_into(&mut self.out, name.as_ref());
        self.out.push_str("\"></a>");
        self
    }

    /// Appends a LaTeX block: `<tg-math-block>expression</tg-math-block>`.
    pub fn math_block(self, expression: impl Render) -> Self {
        self.wrap("<tg-math-block>", expression, "</tg-math-block>")
    }

    /// Appends a "Thinking…" placeholder: `<tg-thinking>content</tg-thinking>`.
    pub fn thinking(self, content: impl Render) -> Self {
        self.wrap("<tg-thinking>", content, "</tg-thinking>")
    }

    /// Appends a disclosure block: `<details><summary>…</summary>…</details>`.
    pub fn details(self, summary: impl Render, content: impl Render) -> Self {
        let mut out = self.out;
        out.push_str("<details><summary>");
        summary.render(&mut out);
        out.push_str("</summary>");
        content.render(&mut out);
        out.push_str("</details>");
        Self { out }
    }

    /// Appends an unordered list `<ul><li>…</li></ul>`.
    pub fn bullet_list<I, S>(self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Render,
    {
        self.list("ul", items)
    }

    /// Appends an ordered list `<ol><li>…</li></ol>`.
    pub fn ordered_list<I, S>(self, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Render,
    {
        self.list("ol", items)
    }

    /// Returns the built HTML.
    pub fn build(self) -> String {
        self.out
    }

    /// Returns the built HTML without consuming the builder.
    pub fn as_str(&self) -> &str {
        &self.out
    }

    /// Returns `true` if nothing has been written yet.
    pub fn is_empty(&self) -> bool {
        self.out.is_empty()
    }

    /// Returns the length of the built HTML in bytes.
    pub fn len(&self) -> usize {
        self.out.len()
    }

    fn wrap(mut self, open: &str, content: impl Render, close: &str) -> Self {
        self.out.push_str(open);
        content.render(&mut self.out);
        self.out.push_str(close);
        self
    }

    fn list<I, S>(mut self, tag: &str, items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Render,
    {
        self.out.push('<');
        self.out.push_str(tag);
        self.out.push('>');
        for item in items {
            self.out.push_str("<li>");
            item.render(&mut self.out);
            self.out.push_str("</li>");
        }
        self.out.push_str("</");
        self.out.push_str(tag);
        self.out.push('>');
        self
    }
}

impl fmt::Display for Html {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.out)
    }
}

impl AsRef<str> for Html {
    fn as_ref(&self) -> &str {
        &self.out
    }
}

impl From<Html> for String {
    fn from(html: Html) -> Self {
        html.out
    }
}

/// Escapes `text` and wraps it into an [`Html`] builder.
impl From<&str> for Html {
    fn from(text: &str) -> Self {
        Html::new().text(text)
    }
}

/// Escapes `text` and wraps it into an [`Html`] builder.
impl From<String> for Html {
    fn from(text: String) -> Self {
        Html::new().text(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_inline_markup() {
        let html = Html::new().text("Hello, ").bold("world").text("!").build();
        assert_eq!(html, "Hello, <b>world</b>!");
    }

    #[test]
    fn escapes_user_input() {
        let html = Html::new()
            .bold("<script> & co")
            .link("a & b", "https://e.com/?q=\"x\"&y=1")
            .build();
        assert_eq!(
            html,
            "<b>&lt;script&gt; &amp; co</b>\
             <a href=\"https://e.com/?q=&quot;x&quot;&amp;y=1\">a &amp; b</a>"
        );
    }

    #[test]
    fn nests_builders() {
        let inner = Html::new().italic("inner");
        let html = Html::new().bold(inner).build();
        assert_eq!(html, "<b><i>inner</i></b>");
    }

    #[test]
    fn builds_rich_blocks() {
        let html = Html::new()
            .heading(1, "Title")
            .paragraph("Intro")
            .bullet_list(["one", "two"])
            .divider()
            .details("More", Html::new().text("Hidden"))
            .build();

        assert_eq!(
            html,
            "<h1>Title</h1>\
             <p>Intro</p>\
             <ul><li>one</li><li>two</li></ul>\
             <hr/>\
             <details><summary>More</summary>Hidden</details>"
        );
    }

    #[test]
    fn clamps_heading_level() {
        assert_eq!(Html::new().heading(0, "a").build(), "<h1>a</h1>");
        assert_eq!(Html::new().heading(9, "a").build(), "<h6>a</h6>");
    }

    #[test]
    fn builds_pre_with_language() {
        let html = Html::new().pre_language("rust", "fn main() {}").build();
        assert_eq!(
            html,
            "<pre><code class=\"language-rust\">fn main() {}</code></pre>"
        );
    }

    #[test]
    fn builds_special_entities() {
        let html = Html::new()
            .mention("Tom", 42)
            .custom_emoji("5368324170671202286", "🙂")
            .build();
        assert_eq!(
            html,
            "<a href=\"tg://user?id=42\">Tom</a>\
             <tg-emoji emoji-id=\"5368324170671202286\">🙂</tg-emoji>"
        );
    }
}
