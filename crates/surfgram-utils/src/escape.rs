//! Low-level escaping helpers.
//!
//! Prefer the [`Html`](crate::html::Html) and [`Markdown`](crate::markdown::Markdown)
//! builders: they escape content for you. These functions are exposed for the
//! cases where the text is assembled by hand.

/// Appends `text` to `out`, escaping it for Telegram HTML.
///
/// `&`, `<` and `>` are replaced with their HTML entities.
pub fn html_into(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

/// Escapes `text` for Telegram HTML.
pub fn html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    html_into(&mut out, text);
    out
}

/// Appends `value` to `out`, escaping it for use inside an HTML attribute.
///
/// In addition to the text escapes, `"` and `'` are replaced with entities.
pub fn html_attr_into(out: &mut String, value: &str) {
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
}

/// Escapes `value` for use inside an HTML attribute.
pub fn html_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    html_attr_into(&mut out, value);
    out
}

/// Appends `text` to `out`, escaping it for Telegram MarkdownV2.
pub fn markdown_v2_into(out: &mut String, text: &str) {
    for ch in text.chars() {
        if matches!(
            ch,
            '\\' | '_'
                | '*'
                | '['
                | ']'
                | '('
                | ')'
                | '~'
                | '`'
                | '>'
                | '#'
                | '+'
                | '-'
                | '='
                | '|'
                | '{'
                | '}'
                | '.'
                | '!'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
}

/// Escapes `text` for Telegram MarkdownV2.
pub fn markdown_v2(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    markdown_v2_into(&mut out, text);
    out
}

/// Appends `code` to `out`, escaping it for inline code or a code block.
///
/// Inside code only `` ` `` and `\` are special.
pub fn markdown_v2_code_into(out: &mut String, code: &str) {
    for ch in code.chars() {
        if matches!(ch, '\\' | '`') {
            out.push('\\');
        }
        out.push(ch);
    }
}

/// Escapes `code` for inline code or a code block in MarkdownV2.
pub fn markdown_v2_code(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    markdown_v2_code_into(&mut out, code);
    out
}

/// Appends `url` to `out`, escaping it for a MarkdownV2 link target.
///
/// Inside `(...)` only `)` and `\` are special.
pub fn markdown_v2_url_into(out: &mut String, url: &str) {
    for ch in url.chars() {
        if matches!(ch, '\\' | ')') {
            out.push('\\');
        }
        out.push(ch);
    }
}

/// Escapes `url` for a MarkdownV2 link target.
pub fn markdown_v2_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    markdown_v2_url_into(&mut out, url);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_html_text() {
        assert_eq!(html("a < b & c > d"), "a &lt; b &amp; c &gt; d");
        assert_eq!(html("nothing"), "nothing");
    }

    #[test]
    fn escapes_html_attributes() {
        assert_eq!(
            html_attr(r#"https://example.com/?a=1&b="x""#),
            "https://example.com/?a=1&amp;b=&quot;x&quot;"
        );
    }

    #[test]
    fn escapes_markdown_v2_text() {
        assert_eq!(markdown_v2("1. a_b *c*"), "1\\. a\\_b \\*c\\*");
        assert_eq!(markdown_v2("plain"), "plain");
    }

    #[test]
    fn escapes_markdown_v2_code() {
        assert_eq!(markdown_v2_code("x = `a`_b(*c*)"), "x = \\`a\\`_b(*c*)");
    }

    #[test]
    fn escapes_markdown_v2_url() {
        assert_eq!(
            markdown_v2_url("https://example.com/a_(b)"),
            "https://example.com/a_(b\\)"
        );
    }
}
