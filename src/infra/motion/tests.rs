use super::*;

#[test]
fn only_a_plain_false_turns_the_motion_off() {
    assert!(parse_reduced("false\n"));
    assert!(!parse_reduced("true\n"));
    assert!(!parse_reduced(""), "sin respuesta se anima");
}
