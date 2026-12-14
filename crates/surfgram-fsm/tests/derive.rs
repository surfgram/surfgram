//! The derive is re-exported next to the runtime trait, so `use surfgram_fsm::*`
//! is enough for both.

use surfgram_fsm::{Flow, Fsm};

#[derive(Fsm, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
enum Registration {
    Name,
    Age { name: String, years: u8 },
    Pair(u64, String),
}

#[test]
fn derive_duplicates_every_variant_shape() {
    let values = [
        Registration::Name,
        Registration::Age {
            name: "Ada".into(),
            years: 36,
        },
        Registration::Pair(7, "x".into()),
    ];
    for value in values {
        assert_eq!(value.duplicate(), value);
    }
}

#[test]
fn flow_is_publicly_constructible_through_extractors() {
    // `Flow` is only built from a context, but naming it here checks that the
    // public type is exported with its state parameter.
    fn assert_flow<S: Fsm>() {}
    assert_flow::<Registration>();
    let _ = std::any::TypeId::of::<Flow<Registration>>();
}
