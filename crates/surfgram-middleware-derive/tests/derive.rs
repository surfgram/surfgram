use surfgram::Message;
use surfgram_middleware::middleware;

#[middleware]
async fn mw(_message: Message) -> Option<i32> {
    Some(1)
}

#[test]
fn middleware_macro_compiles() {
    let _ = mw;
}
