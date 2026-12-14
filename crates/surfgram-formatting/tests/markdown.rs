use surfgram_formatting::prelude::*;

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

#[test]
fn builds_expandable_blockquote() {
    let text = Markdown::new()
        .expandable_blockquote(Markdown::new().text("one\ntwo"))
        .build();
    assert_eq!(text, "**>one\n>two||");
}

#[test]
fn builds_expandable_blockquote_after_text() {
    let text = Markdown::new()
        .text("Before ")
        .expandable_blockquote("hidden")
        .text(" after")
        .build();
    assert_eq!(text, "Before **>hidden|| after");
}
