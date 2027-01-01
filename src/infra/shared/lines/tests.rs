use super::*;

#[test]
fn every_line_comes_without_its_line_break() {
    let lines: Vec<String> = of(&b"uno\ndos\r\n\ntres"[..]).collect();
    assert_eq!(lines, ["uno", "dos", "", "tres"]);
    assert_eq!(of(&b""[..]).count(), 0);
}

#[test]
fn a_line_that_is_not_utf8_is_read_as_well_as_it_can_be() {
    // «Sesión» en Latin-1: la ó es el byte F3, que suelto no es UTF-8.
    let lines: Vec<String> = of(&b"antes\nSesi\xF3n\ndespu\xC3\xA9s\n"[..]).collect();
    assert_eq!(lines, ["antes", "Sesi\u{FFFD}n", "después"]);
}
