//! Typed `callback_data`: the derive generates the prefix, version, compact
//! positional encoding and the 64-byte check. Signing is optional.
//!
//! Run with `BOT_TOKEN=<token> cargo run -p surfgram --example callback_codec --features callback-codec`.
//! (The `callback-codec` feature is required.)

use surfgram::callback_codec::{HmacSha256, SignedCallbackData};
use surfgram::{
    Bot, CallbackData, CallbackQuery, InputInlineKeyboardButton, InputInlineKeyboardMarkup, Message,
};

#[derive(CallbackData, Debug, PartialEq)]
#[callback(prefix = "product", version = 1)]
enum ProductCallback {
    Open { id: u64 },
    Delete { id: u64 },
}

#[surfgram::on_message("/start")]
async fn start(message: Message) -> Result<(), surfgram::Error> {
    let open = ProductCallback::Open { id: 1 }
        .encode()
        .expect("fits 64 bytes");
    let del = ProductCallback::Delete { id: 2 }
        .encode()
        .expect("fits 64 bytes");

    // The button data is the encoded callback_data.
    let keyboard = InputInlineKeyboardMarkup::new(vec![vec![
        InputInlineKeyboardButton::new("Open").callback_data(open),
        InputInlineKeyboardButton::new("Delete").callback_data(del),
    ]]);

    let _ = message
        .send_message("What do you want to do?")
        .reply_markup(keyboard)
        .await?;
    Ok(())
}

#[surfgram::on_message("/sign")]
async fn sign(message: Message) -> Result<(), surfgram::Error> {
    let signer = HmacSha256::new("secret");
    let signed = ProductCallback::Delete { id: 7 }
        .encode_signed(&signer)
        .expect("fits");
    let verified = ProductCallback::decode_signed(&signed, &signer).expect("valid signature");
    assert_eq!(verified, ProductCallback::Delete { id: 7 });
    message.send_message(format!("signed: {signed}")).await?;
    Ok(())
}

#[surfgram::on_callback_query]
async fn product(query: CallbackQuery) -> Result<(), surfgram::Error> {
    let data = query.data.clone().unwrap_or_default();
    if let Ok(ProductCallback::Open { id }) = ProductCallback::decode(&data) {
        let _ = query
            .answer_callback_query()
            .text(format!("opening {id}"))
            .await?;
    } else if let Ok(ProductCallback::Delete { id }) = ProductCallback::decode(&data) {
        let _ = query
            .answer_callback_query()
            .text(format!("deleting {id}"))
            .await?;
    }
    Ok(())
}

#[surfgram::bot]
async fn main() -> Result<(), surfgram::Error> {
    let token = std::env::var("BOT_TOKEN").expect("BOT_TOKEN is not set");

    Bot::new(token).start_polling().await?;
    Ok(())
}
