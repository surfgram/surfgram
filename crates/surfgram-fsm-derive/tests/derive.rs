use surfgram_fsm::Fsm;

#[derive(Fsm, Clone, Debug, PartialEq)]
enum S {
    A,
    B { x: i32 },
}

#[test]
fn derives_fsm() {
    let s = S::B { x: 1 };
    assert_eq!(s.duplicate(), s);
}
