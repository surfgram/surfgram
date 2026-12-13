use surfgram_formatting::prelude::*;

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
