use super::*;

#[test]
fn only_prefer_dark_is_dark() {
    assert_eq!(parse_scheme("'prefer-dark'\n"), Appearance::Dark);
    assert_eq!(parse_scheme("'prefer-light'\n"), Appearance::Light);
    assert_eq!(parse_scheme("'default'\n"), Appearance::Light);
    assert_eq!(
        parse_scheme("color-scheme: 'prefer-dark'"),
        Appearance::Dark
    );
}
