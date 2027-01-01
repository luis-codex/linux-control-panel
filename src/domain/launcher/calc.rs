//! La calculadora del buscador: de lo que se escribe («12*7», «15% de 80») a su resultado.
//!
//! Entiende sumas, restas, productos, divisiones, potencias, paréntesis, raíces, π y
//! porcentajes. Lo que no es una cuenta entera y bien escrita no da nada: quien busca «7zip»
//! no quiere un número.

use std::f64::consts::PI;

#[cfg(test)]
mod tests;

/// Con cuántas cifras se escribe un resultado como mucho.
const DIGITS: i32 = 10;
/// La cuenta más larga que se intenta: nadie teclea más, y así no se anida sin fin.
const LONGEST: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token {
    Number(f64),
    Plus,
    Minus,
    Times,
    Over,
    Power,
    Percent,
    Open,
    Close,
    Root,
    Pi,
    /// «de» u «of», tras un porcentaje: «15% de 80».
    Of,
}

/// Qué separa los decimales de un número.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    None,
    Point,
    Comma,
}

/// El resultado de la cuenta escrita en `text`, como se enseña y se copia. `None`: no es una
/// cuenta, o no tiene resultado.
pub fn answer(text: &str) -> Option<String> {
    // «2+2=» y «=2+2» son la misma cuenta.
    let text = text.trim().trim_matches('=');
    let (tokens, comma) = tokens(text)?;
    if tokens.len() > LONGEST {
        return None;
    }
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        operations: 0,
    };
    let value = parser.sum()?;
    let whole = parser.at == tokens.len() && parser.operations > 0 && value.is_finite();
    whole.then(|| written(value, comma))
}

/// Lo escrito, pieza a pieza, y si los decimales iban con coma: entonces el resultado también.
fn tokens(text: &str) -> Option<(Vec<Token>, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let run = |from: usize, wanted: fn(char) -> bool| -> String {
        chars[from..]
            .iter()
            .take_while(|sign| wanted(**sign))
            .collect()
    };
    let (mut tokens, mut marks, mut at) = (Vec::new(), Vec::new(), 0);
    while let Some(&sign) = chars.get(at) {
        let (token, length) = match sign {
            _ if sign.is_whitespace() => {
                at += 1;
                continue;
            }
            '0'..='9' | '.' | ',' => {
                let written = run(at, |sign| {
                    sign.is_ascii_digit() || sign == '.' || sign == ','
                });
                let (value, mark) = number(&written)?;
                marks.push(mark);
                (Token::Number(value), written.chars().count())
            }
            '+' => (Token::Plus, 1),
            '-' | '−' => (Token::Minus, 1),
            '*' if chars.get(at + 1) == Some(&'*') => (Token::Power, 2),
            '*' | '×' | '·' => (Token::Times, 1),
            '/' | '÷' => (Token::Over, 1),
            '^' => (Token::Power, 1),
            '%' => (Token::Percent, 1),
            '(' => (Token::Open, 1),
            ')' => (Token::Close, 1),
            '√' => (Token::Root, 1),
            'π' => (Token::Pi, 1),
            _ if sign.is_alphabetic() => {
                let word = run(at, char::is_alphabetic);
                let token = match word.to_lowercase().as_str() {
                    "x" => Token::Times,
                    "sqrt" | "raiz" | "raíz" => Token::Root,
                    "pi" => Token::Pi,
                    "de" | "of" => Token::Of,
                    _ => return None,
                };
                (token, word.chars().count())
            }
            _ => return None,
        };
        tokens.push(token);
        at += length;
    }
    let comma = marks.contains(&Mark::Comma) && !marks.contains(&Mark::Point);
    Some((tokens, comma))
}

/// Un número como se escribe a mano: con punto o coma decimal y, si lleva los dos, con el otro
/// separando los miles. «1,234» puede ser mil y pico o uno y pico: no se adivina.
fn number(written: &str) -> Option<(f64, Mark)> {
    let count = |mark: char| written.matches(mark).count();
    let last = |mark: char| written.rfind(mark);
    let (commas, points) = (count(','), count('.'));
    // Separa los decimales lo que está una sola vez y más a la derecha.
    let mark = match (commas, points) {
        (0, 0) => Mark::None,
        (0, 1) => Mark::Point,
        (1, 0) => Mark::Comma,
        (_, 1) if last('.') > last(',') => Mark::Point,
        (1, _) if last(',') > last('.') => Mark::Comma,
        // Varias comas y ningún punto: solo pueden separar miles.
        (_, 0) => Mark::None,
        _ => return None,
    };
    let (whole, decimals) = match mark {
        Mark::None => (written, ""),
        Mark::Point => written.rsplit_once('.')?,
        Mark::Comma => written.rsplit_once(',')?,
    };
    let thousands = if mark == Mark::Comma { '.' } else { ',' };
    let groups: Vec<&str> = whole.split(thousands).collect();
    let threes = |groups: &[&str]| groups.iter().all(|group| group.len() == 3);
    if groups.len() > 1 && !((1..=3).contains(&groups[0].len()) && threes(&groups[1..])) {
        return None;
    }
    let unclear = mark == Mark::Comma
        && points == 0
        && (1..=3).contains(&whole.len())
        && decimals.len() == 3
        && !whole.starts_with('0');
    let digits = groups.concat();
    if unclear || (digits.is_empty() && decimals.is_empty()) {
        return None;
    }
    let value = format!("0{digits}.{decimals}0").parse().ok()?;
    Some((value, mark))
}

/// `value` con diez cifras como mucho y sin ceros de más; con coma decimal si así se escribió.
fn written(value: f64, comma: bool) -> String {
    // El cero negativo se escribe sin signo.
    let value = if value == 0.0 { 0.0 } else { value };
    let size = value.abs();
    let trimmed = |text: &str| match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
        false => text.to_string(),
    };
    let text = if size != 0.0 && !(1e-9..1e15).contains(&size) {
        // Demasiado grande o demasiado pequeño para escribirlo cifra a cifra.
        let precision = usize::try_from(DIGITS - 1).unwrap_or_default();
        let text = format!("{value:.precision$e}");
        match text.split_once('e') {
            Some((mantissa, exponent)) => format!("{}e{exponent}", trimmed(mantissa)),
            None => text,
        }
    } else {
        let magnitude = if size == 0.0 {
            0
        } else {
            size.log10().floor() as i32
        };
        let decimals = usize::try_from((DIGITS - 1 - magnitude).clamp(0, 15)).unwrap_or_default();
        trimmed(&format!("{value:.decimals$}"))
    };
    if comma { text.replace('.', ",") } else { text }
}

/// Un valor a medio calcular. `percent`: es un porcentaje suelto («10%»), que sumado o restado
/// a algo se toma de ese algo.
#[derive(Clone, Copy)]
struct Value {
    number: f64,
    percent: bool,
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    /// Cuántas operaciones lleva: un número solo no es una cuenta.
    operations: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.at).copied()
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.peek()?;
        self.at += 1;
        Some(token)
    }

    /// Sumas y restas.
    fn sum(&mut self) -> Option<f64> {
        let mut total = self.product()?.number;
        loop {
            let sign = match self.peek() {
                Some(Token::Plus) => 1.0,
                Some(Token::Minus) => -1.0,
                _ => return Some(total),
            };
            self.at += 1;
            let term = self.product()?;
            // «200 + 10%» suma el diez por ciento de lo que ya hay.
            let part = if term.percent {
                total * term.number
            } else {
                term.number
            };
            total += sign * part;
            self.operations += 1;
        }
    }

    /// Productos, divisiones y restos; también el producto sin signo de «2(3+4)» o «2 π».
    fn product(&mut self) -> Option<Value> {
        let mut left = self.signed()?;
        loop {
            let number = match self.peek() {
                Some(Token::Times) => {
                    self.at += 1;
                    left.number * self.signed()?.number
                }
                Some(Token::Over) => {
                    self.at += 1;
                    left.number / self.signed()?.number
                }
                // Un «%» que llega hasta aquí lleva un valor detrás: es el resto.
                Some(Token::Percent) => {
                    self.at += 1;
                    left.number % self.signed()?.number
                }
                Some(Token::Of) if left.percent => {
                    self.at += 1;
                    left.number * self.signed()?.number
                }
                Some(Token::Open | Token::Root | Token::Pi) => left.number * self.power()?.number,
                _ => return Some(left),
            };
            left = Value {
                number,
                percent: false,
            };
            self.operations += 1;
        }
    }

    /// Un signo delante: «-2^2» es −(2²).
    fn signed(&mut self) -> Option<Value> {
        match self.peek() {
            Some(Token::Minus) => {
                self.at += 1;
                let value = self.signed()?;
                Some(Value {
                    number: -value.number,
                    ..value
                })
            }
            Some(Token::Plus) => {
                self.at += 1;
                self.signed()
            }
            _ => self.power(),
        }
    }

    /// Potencias, de derecha a izquierda: «2^3^2» es 2⁹.
    fn power(&mut self) -> Option<Value> {
        let base = self.postfix()?;
        if self.peek() != Some(Token::Power) {
            return Some(base);
        }
        self.at += 1;
        let exponent = self.signed()?;
        self.operations += 1;
        Some(Value {
            number: base.number.powf(exponent.number),
            percent: false,
        })
    }

    /// Un valor y, detrás, su «%» si es un porcentaje y no un resto.
    fn postfix(&mut self) -> Option<Value> {
        let mut value = Value {
            number: self.primary()?,
            percent: false,
        };
        while self.peek() == Some(Token::Percent) && !self.operand_at(self.at + 1) {
            self.at += 1;
            value = Value {
                number: value.number / 100.0,
                percent: true,
            };
            self.operations += 1;
        }
        Some(value)
    }

    /// Si en `at` empieza un valor.
    fn operand_at(&self, at: usize) -> bool {
        matches!(
            self.tokens.get(at),
            Some(Token::Number(_) | Token::Open | Token::Root | Token::Pi)
        )
    }

    fn primary(&mut self) -> Option<f64> {
        match self.next()? {
            Token::Number(number) => Some(number),
            Token::Pi => Some(PI),
            Token::Open => {
                let inside = self.sum()?;
                // Un paréntesis sin cerrar al final se da por cerrado: se está escribiendo.
                match self.peek() {
                    Some(Token::Close) => {
                        self.at += 1;
                        Some(inside)
                    }
                    None => Some(inside),
                    Some(_) => None,
                }
            }
            // La raíz es de lo que tiene justo detrás: «√9», «sqrt(9)».
            Token::Root => {
                self.operations += 1;
                Some(self.primary()?.sqrt())
            }
            _ => None,
        }
    }
}
