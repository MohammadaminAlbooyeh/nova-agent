//! A small recursive-descent evaluator for arithmetic expressions.
//!
//! Only numbers, arithmetic operators, parentheses and a fixed set of
//! functions are understood, so no input can ever execute code.
//! Operator precedence and division semantics follow Python. Integers are
//! limited to 128 bits, and input length and nesting are bounded.

const MAX_LENGTH: usize = 1000;
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Number {
    Int(i128),
    Float(f64),
}

use Number::{Float, Int};

impl Number {
    fn as_f64(self) -> f64 {
        match self {
            Int(i) => i as f64,
            Float(f) => f,
        }
    }

    fn less_than(self, other: Number) -> bool {
        match (self, other) {
            (Int(a), Int(b)) => a < b,
            (a, b) => a.as_f64() < b.as_f64(),
        }
    }
}

type Result<T> = std::result::Result<T, String>;

fn overflow() -> String {
    "number too large".to_string()
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(Number),
    Name(String),
    Op(&'static str),
}

fn tokenize(input: &str) -> Result<Vec<Token>> {
    const OPERATORS: [&str; 12] = ["**", "//", "+", "-", "*", "/", "%", "(", ")", "[", "]", ","];
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || c == b'.' {
            let start = i;
            let mut is_float = false;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                is_float |= bytes[i] == b'.';
                i += 1;
            }
            if i < bytes.len() && (bytes[i] | 0x20) == b'e' {
                is_float = true;
                i += 1;
                if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let text = &input[start..i];
            let number = if is_float {
                Float(
                    text.parse()
                        .map_err(|_| format!("invalid number '{text}'"))?,
                )
            } else {
                Int(text.parse().map_err(|_| overflow())?)
            };
            tokens.push(Token::Num(number));
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(Token::Name(input[start..i].to_string()));
        } else {
            let op = OPERATORS
                .iter()
                .find(|op| bytes[i..].starts_with(op.as_bytes()))
                .ok_or_else(|| "unsupported character in expression".to_string())?;
            tokens.push(Token::Op(op));
            i += op.len();
        }
    }
    Ok(tokens)
}

/// A function argument: a single number, or a list such as `[1, 2]`.
enum Arg {
    One(Number),
    Many(Vec<Number>),
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn eat(&mut self, op: &str) -> bool {
        let found = matches!(self.tokens.get(self.pos), Some(Token::Op(o)) if *o == op);
        if found {
            self.pos += 1;
        }
        found
    }

    fn expect(&mut self, op: &str) -> Result<()> {
        if self.eat(op) {
            Ok(())
        } else {
            Err(format!("expected '{op}'"))
        }
    }

    fn expression(&mut self) -> Result<Number> {
        let mut value = self.term()?;
        loop {
            if self.eat("+") {
                value = add(value, self.term()?)?;
            } else if self.eat("-") {
                value = subtract(value, self.term()?)?;
            } else {
                return Ok(value);
            }
        }
    }

    fn term(&mut self) -> Result<Number> {
        let mut value = self.unary()?;
        loop {
            if self.eat("*") {
                value = multiply(value, self.unary()?)?;
            } else if self.eat("/") {
                value = divide(value, self.unary()?)?;
            } else if self.eat("//") {
                value = floor_divide(value, self.unary()?)?;
            } else if self.eat("%") {
                value = modulo(value, self.unary()?)?;
            } else {
                return Ok(value);
            }
        }
    }

    /// Every recursive path goes through here, so this bounds the stack depth.
    fn unary(&mut self) -> Result<Number> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("expression is nested too deeply".to_string());
        }
        let value = if self.eat("-") {
            match self.unary()? {
                Int(i) => Int(i.checked_neg().ok_or_else(overflow)?),
                Float(f) => Float(-f),
            }
        } else if self.eat("+") {
            self.unary()?
        } else {
            self.power()?
        };
        self.depth -= 1;
        Ok(value)
    }

    /// `**` binds tighter than a leading minus and is right-associative.
    fn power(&mut self) -> Result<Number> {
        let base = self.atom()?;
        if self.eat("**") {
            power(base, self.unary()?)
        } else {
            Ok(base)
        }
    }

    fn atom(&mut self) -> Result<Number> {
        let token = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        match token {
            Some(Token::Num(n)) => Ok(n),
            Some(Token::Op("(")) => {
                let value = self.expression()?;
                self.expect(")")?;
                Ok(value)
            }
            Some(Token::Name(name)) => {
                self.expect("(")?;
                let args = self.arguments(")")?;
                call(&name, args)
            }
            _ => Err("invalid syntax".to_string()),
        }
    }

    /// Comma-separated arguments up to `close`; a trailing comma is allowed.
    fn arguments(&mut self, close: &str) -> Result<Vec<Arg>> {
        let mut args = Vec::new();
        while !self.eat(close) {
            args.push(self.argument()?);
            if !self.eat(",") {
                self.expect(close)?;
                break;
            }
        }
        Ok(args)
    }

    fn argument(&mut self) -> Result<Arg> {
        if self.eat("[") {
            let mut items = Vec::new();
            while !self.eat("]") {
                items.push(self.expression()?);
                if !self.eat(",") {
                    self.expect("]")?;
                    break;
                }
            }
            Ok(Arg::Many(items))
        } else {
            self.expression().map(Arg::One)
        }
    }
}

fn arithmetic(
    a: Number,
    b: Number,
    int_op: fn(i128, i128) -> Option<i128>,
    float_op: fn(f64, f64) -> f64,
) -> Result<Number> {
    match (a, b) {
        (Int(a), Int(b)) => int_op(a, b).map(Int).ok_or_else(overflow),
        (a, b) => Ok(Float(float_op(a.as_f64(), b.as_f64()))),
    }
}

fn add(a: Number, b: Number) -> Result<Number> {
    arithmetic(a, b, i128::checked_add, |a, b| a + b)
}

fn subtract(a: Number, b: Number) -> Result<Number> {
    arithmetic(a, b, i128::checked_sub, |a, b| a - b)
}

fn multiply(a: Number, b: Number) -> Result<Number> {
    arithmetic(a, b, i128::checked_mul, |a, b| a * b)
}

fn check_divisor(b: Number) -> Result<()> {
    if b.as_f64() == 0.0 {
        Err("division by zero".to_string())
    } else {
        Ok(())
    }
}

fn divide(a: Number, b: Number) -> Result<Number> {
    check_divisor(b)?;
    Ok(Float(a.as_f64() / b.as_f64()))
}

/// Remainder with the sign of the divisor, as in Python.
fn float_mod(a: f64, b: f64) -> f64 {
    let r = a % b;
    if r != 0.0 && (r < 0.0) != (b < 0.0) {
        r + b
    } else {
        r
    }
}

fn floor_divide(a: Number, b: Number) -> Result<Number> {
    check_divisor(b)?;
    match (a, b) {
        (Int(a), Int(b)) => {
            let q = a.checked_div(b).ok_or_else(overflow)?;
            let adjust = a % b != 0 && (a < 0) != (b < 0);
            Ok(Int(if adjust { q - 1 } else { q }))
        }
        (a, b) => {
            let (a, b) = (a.as_f64(), b.as_f64());
            Ok(Float(((a - float_mod(a, b)) / b).round()))
        }
    }
}

fn modulo(a: Number, b: Number) -> Result<Number> {
    check_divisor(b)?;
    match (a, b) {
        (Int(a), Int(b)) => {
            // checked_rem only fails for MIN % -1, whose remainder is 0.
            let r = a.checked_rem(b).unwrap_or(0);
            Ok(Int(if r != 0 && (r < 0) != (b < 0) {
                r + b
            } else {
                r
            }))
        }
        (a, b) => Ok(Float(float_mod(a.as_f64(), b.as_f64()))),
    }
}

fn power(base: Number, exponent: Number) -> Result<Number> {
    if let (Int(b), Int(e)) = (base, exponent) {
        if e >= 0 {
            let e = u32::try_from(e).map_err(|_| overflow())?;
            return b.checked_pow(e).map(Int).ok_or_else(overflow);
        }
    }
    let (b, e) = (base.as_f64(), exponent.as_f64());
    if b == 0.0 && e < 0.0 {
        return Err("division by zero".to_string());
    }
    let result = b.powf(e);
    if result.is_nan() {
        Err("result is not a real number".to_string())
    } else if result.is_infinite() {
        Err(overflow())
    } else {
        Ok(Float(result))
    }
}

fn to_int(f: f64) -> Result<Number> {
    // i128::MAX as f64 is 2^127, the first value that does not fit.
    if f.is_finite() && f.abs() < i128::MAX as f64 {
        Ok(Int(f as i128))
    } else {
        Err(overflow())
    }
}

/// `round()` with Python's round-half-to-even behaviour.
fn round(value: Number, digits: Option<Number>) -> Result<Number> {
    let digits = match digits {
        None => {
            return match value {
                Int(i) => Ok(Int(i)),
                Float(f) => to_int(f.round_ties_even()),
            }
        }
        Some(Int(d)) => d.clamp(-400, 400) as i32,
        Some(Float(_)) => return Err("round() digits must be an integer".to_string()),
    };
    match value {
        Int(i) if digits >= 0 => Ok(Int(i)),
        Int(i) => {
            let Some(scale) = 10i128.checked_pow(digits.unsigned_abs()) else {
                return Ok(Int(0));
            };
            let (q, r) = (i.div_euclid(scale), i.rem_euclid(scale));
            let up = r > scale - r || (r == scale - r && q % 2 != 0);
            (q + i128::from(up))
                .checked_mul(scale)
                .map(Int)
                .ok_or_else(overflow)
        }
        Float(f) if !f.is_finite() => Ok(Float(f)),
        // Formatting rounds the exact binary value, which matches CPython.
        Float(f) if digits >= 0 => format!("{:.*}", digits as usize, f)
            .parse()
            .map(Float)
            .map_err(|_| overflow()),
        Float(f) => {
            let scale = 10f64.powi(-digits);
            if scale.is_infinite() {
                Ok(Float(0.0 * f))
            } else {
                Ok(Float((f / scale).round_ties_even() * scale))
            }
        }
    }
}

/// `min`/`max`: the first best item wins and keeps its original type.
fn pick(args: Vec<Arg>, better: fn(Number, Number) -> bool) -> Result<Number> {
    let items = match <[Arg; 1]>::try_from(args) {
        Ok([Arg::Many(items)]) => items,
        Ok([Arg::One(_)]) => return Err("expected a list or at least two numbers".to_string()),
        Err(args) => args
            .into_iter()
            .map(|arg| match arg {
                Arg::One(n) => Ok(n),
                Arg::Many(_) => Err("cannot compare a list".to_string()),
            })
            .collect::<Result<_>>()?,
    };
    items
        .into_iter()
        .reduce(|best, n| if better(n, best) { n } else { best })
        .ok_or_else(|| "expected at least one number".to_string())
}

fn call(name: &str, args: Vec<Arg>) -> Result<Number> {
    let wrong_args = || Err(format!("invalid arguments for {name}()"));
    match name {
        "min" => pick(args, |a, b| a.less_than(b)),
        "max" => pick(args, |a, b| b.less_than(a)),
        "sum" => {
            let mut args = args.into_iter();
            match (args.next(), args.next(), args.next()) {
                (Some(Arg::Many(items)), None, None) => items.into_iter().try_fold(Int(0), add),
                (Some(Arg::Many(items)), Some(Arg::One(start)), None) => {
                    items.into_iter().try_fold(start, add)
                }
                _ => wrong_args(),
            }
        }
        "abs" | "int" | "float" | "round" | "pow" => {
            let numbers: Option<Vec<Number>> = args
                .into_iter()
                .map(|arg| match arg {
                    Arg::One(n) => Some(n),
                    Arg::Many(_) => None,
                })
                .collect();
            let Some(numbers) = numbers else {
                return wrong_args();
            };
            match (name, numbers.as_slice()) {
                ("abs", [Int(i)]) => i.checked_abs().map(Int).ok_or_else(overflow),
                ("abs", [Float(f)]) => Ok(Float(f.abs())),
                ("int", [Int(i)]) => Ok(Int(*i)),
                ("int", [Float(f)]) => to_int(*f),
                ("float", [n]) => Ok(Float(n.as_f64())),
                ("round", [n]) => round(*n, None),
                ("round", [n, d]) => round(*n, Some(*d)),
                ("pow", [b, e]) => power(*b, *e),
                _ => wrong_args(),
            }
        }
        _ => Err(format!("unknown function '{name}'")),
    }
}

pub fn evaluate(input: &str) -> Result<Number> {
    if input.len() > MAX_LENGTH {
        return Err("expression is too long".to_string());
    }
    let mut parser = Parser {
        tokens: tokenize(input)?,
        pos: 0,
        depth: 0,
    };
    let value = parser.expression()?;
    if parser.pos < parser.tokens.len() {
        return Err("invalid syntax".to_string());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_python_precedence_and_division() {
        assert_eq!(evaluate("-2 ** 2"), Ok(Int(-4)));
        assert_eq!(evaluate("7 // -2"), Ok(Int(-4)));
        assert_eq!(evaluate("-7 % 3"), Ok(Int(2)));
        assert_eq!(evaluate("round(2.5)"), Ok(Int(2)));
    }

    #[test]
    fn rejects_code_and_unbounded_input() {
        assert!(evaluate("().__class__").is_err());
        assert!(evaluate("__import__(1)").is_err());
        assert!(evaluate("9 ** 9 ** 9").is_err());
        assert!(evaluate(&"(".repeat(900)).is_err());
    }
}
