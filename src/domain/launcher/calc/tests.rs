use super::answer;

fn is(text: &str, result: &str) {
    assert_eq!(answer(text).as_deref(), Some(result), "{text}");
}

#[test]
fn the_four_operations_keep_their_order() {
    is("12*7", "84");
    is("2+3*4", "14");
    is("(2+3)*4", "20");
    is("10/4", "2.5");
    is("10-2-3", "5");
    is("8/2/2", "2");
    is("3*-2", "-6");
    is("3--2", "5");
    is("  2 + 2 = ", "4");
    is("=1+1", "2");
}

#[test]
fn powers_roots_and_pi() {
    is("2^10", "1024");
    is("2**3", "8");
    is("-2^2", "-4");
    is("2^-1", "0.5");
    is("2^3^2", "512");
    is("sqrt(144)", "12");
    is("√9", "3");
    is("Raíz 2", "1.414213562");
    is("sqrt(16)+1", "5");
    is("π*2", "6.283185307");
}

#[test]
fn a_product_needs_no_sign_before_a_parenthesis_or_pi() {
    is("2(3+4)", "14");
    is("(1+1)(2+2)", "8");
    is("2 pi", "6.283185307");
    is("2(3)^2", "18");
}

/// Mientras se escribe, lo que falta por cerrar se da por cerrado.
#[test]
fn an_open_parenthesis_at_the_end_counts_as_closed() {
    is("2*(3+4", "14");
    is("((1+2)*3", "9");
}

#[test]
fn the_signs_people_type() {
    is("3x4", "12");
    is("3 X 4", "12");
    is("3 × 4", "12");
    is("2·3", "6");
    is("12 ÷ 4", "3");
    is("5 − 2", "3");
}

#[test]
fn percentages() {
    is("15% de 80", "12");
    is("15% of 80", "12");
    is("200 + 10%", "220");
    is("100-20%", "80");
    is("50%", "0.5");
    is("10%*50", "5");
    is("(10+5)% de 200", "30");
    // Con un valor detrás, es el resto de dividir.
    is("10 % 3", "1");
    is("17%5+1", "3");
}

#[test]
fn decimals_go_with_a_point_or_a_comma_and_come_back_the_same_way() {
    is("3.5*2", "7");
    is("0.1+0.2", "0.3");
    is(".5+.5", "1");
    is("1/3", "0.3333333333");
    is("3,5*2,1", "7,35");
    is("1,5+1", "2,5");
    is("0,125*2", "0,25");
    is("1/3+0,0", "0,3333333333");
    // Mezclados, manda el punto.
    is("1,5+1.5", "3");
}

#[test]
fn thousands_are_understood_when_there_is_no_doubt() {
    is("1,234.5*2", "2469");
    is("1.234,5*2", "2469");
    is("1,234,567+1", "1234568");
    is("1234,567*2", "2469,134");
    // «1,234» puede ser mil doscientos treinta y cuatro o uno coma dos tres cuatro.
    assert_eq!(answer("1,234*2"), None);
    assert_eq!(answer("12,345+1"), None);
}

#[test]
fn big_and_small_results_stay_readable() {
    is("1000000*1000000", "1000000000000");
    is("2^64", "1.844674407e19");
    is("1/1000000000000", "1e-12");
    is("0.1*3", "0.3");
    is("123456.789*1000", "123456789");
    is("5-5", "0");
    is("-1*0", "0");
    is("2/3*3", "2");
}

/// Quien busca una aplicación no quiere un número, y una cuenta a medias no tiene resultado.
#[test]
fn what_is_not_a_whole_sum_gives_nothing() {
    for text in [
        "", " ", "42", "-5", "3,5", "pi", "(7)", "12*", "*7", "2+", "7zip", "c++", "3d", "x", "de",
        "hola", "1 2", "2 de 3", "1.2.3+1", "1,2,3+1", "1..2+1", ".", ",+1", "()", "2+(", "2+)",
        "(2+3))", "2 $ 3", "1/0", "0/0", "5%0", "sqrt(-4)", "sqrt", "2^",
    ] {
        assert_eq!(answer(text), None, "«{text}»");
    }
}

#[test]
fn a_sum_too_long_to_be_typed_is_not_tried() {
    let long = "1+".repeat(150) + "1";
    assert_eq!(answer(&long), None);
    let short = "1+".repeat(50) + "1";
    assert_eq!(answer(&short).as_deref(), Some("51"));
}
