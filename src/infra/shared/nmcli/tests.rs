use super::*;

#[test]
fn fields_are_split_and_unescaped() {
    assert_eq!(
        split_terse(r"wifi:connected:Casa\: 5G"),
        ["wifi", "connected", "Casa: 5G"]
    );
    assert_eq!(split_terse(r"a\\b:c"), [r"a\b", "c"]);
    assert_eq!(split_terse("*::70:"), ["*", "", "70", ""]);
}
