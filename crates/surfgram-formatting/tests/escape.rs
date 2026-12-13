use surfgram_formatting::escape::{
    html, html_attr, markdown_v2, markdown_v2_code, markdown_v2_url,
};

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
