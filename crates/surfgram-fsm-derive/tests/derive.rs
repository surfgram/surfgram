use surfgram_fsm::Fsm;

#[derive(Fsm, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
enum S {
    A,
    B { x: i32 },
}

#[test]
fn derives_fsm() {
    let s = S::B { x: 1 };
    assert_eq!(s.duplicate(), s);
}
