//! Smarter worded problem-solving for the English layer.
//!
//! Two entry points, wired into `english::answer_question`:
//! - `answer_word_problems` — keyword-triggered templates: date
//!   arithmetic, value conversions, number theory (primes, gcd,
//!   factorial, fibonacci, factors), statistics, combinatorics,
//!   geometry formulas, finance (interest, discount, ratio),
//!   motion/work problems, and sum/age algebra problems. Answers
//!   include brief working steps. Runs early (after small talk),
//!   before the date/time handler, so explicit-date questions
//!   ("what weekday was 2026-12-25?") are not shadowed.
//! - `answer_word_arithmetic` — a catch-all evaluator for chained
//!   worded arithmetic ("two hundred plus fifty squared"). Runs
//!   last, after the existing arithmetic handler, so it only sees
//!   questions nothing else claimed.
//!
//! Everything is deterministic numeric computation (f64); any
//! parse failure returns `None` and the caller falls through.

use std::f64::consts::PI;

// ---------------------------------------------------------------------------
// Tokenising and number parsing (digits, decimals, English words, fractions)
// ---------------------------------------------------------------------------

/// Whitespace tokens, edge-trimmed of punctuation (internal
/// `. , : % / -` kept so "2.5", "1,000", "2:3", "20%", "km/h",
/// "2026-12-25", "-5" survive).
fn tokens(s: &str) -> Vec<String> {
    s.split_whitespace()
        .map(|t| {
            t.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, ':' | '%' | '/' | '-' | '!'))
                .to_string()
        })
        .filter(|t| !t.is_empty())
        .collect()
}

fn has(toks: &[String], w: &str) -> bool {
    toks.iter().any(|t| t == w)
}

fn unit_value(w: &str) -> Option<f64> {
    Some(match w {
        "zero" => 0.0,
        "one" => 1.0,
        "two" => 2.0,
        "three" => 3.0,
        "four" => 4.0,
        "five" => 5.0,
        "six" => 6.0,
        "seven" => 7.0,
        "eight" => 8.0,
        "nine" => 9.0,
        "ten" => 10.0,
        "eleven" => 11.0,
        "twelve" => 12.0,
        "thirteen" => 13.0,
        "fourteen" => 14.0,
        "fifteen" => 15.0,
        "sixteen" => 16.0,
        "seventeen" => 17.0,
        "eighteen" => 18.0,
        "nineteen" => 19.0,
        _ => return None,
    })
}

fn tens_value(w: &str) -> Option<f64> {
    Some(match w {
        "twenty" => 20.0,
        "thirty" => 30.0,
        "forty" => 40.0,
        "fifty" => 50.0,
        "sixty" => 60.0,
        "seventy" => 70.0,
        "eighty" => 80.0,
        "ninety" => 90.0,
        _ => return None,
    })
}

fn fraction_denominator(w: &str) -> Option<f64> {
    Some(match w {
        "half" | "halves" => 2.0,
        "third" | "thirds" => 3.0,
        "quarter" | "quarters" => 4.0,
        "fifth" | "fifths" => 5.0,
        "sixth" | "sixths" => 6.0,
        "seventh" | "sevenths" => 7.0,
        "eighth" | "eighths" => 8.0,
        "ninth" | "ninths" => 9.0,
        "tenth" | "tenths" => 10.0,
        "hundredth" | "hundredths" => 100.0,
        _ => return None,
    })
}

/// Parse a digit token like "2.5", "1,000", "20%", "-5".
/// Returns None for non-numeric tokens.
fn parse_digit_token(t: &str) -> Option<f64> {
    let cleaned: String = t.chars().filter(|c| *c != ',' && *c != '%').collect();
    if cleaned.is_empty() || !cleaned.chars().next().map(|c| c.is_ascii_digit() || c == '-').unwrap_or(false) {
        return None;
    }
    cleaned.parse::<f64>().ok()
}

fn is_number_start(t: &str) -> bool {
    parse_digit_token(t).is_some()
        || unit_value(t).is_some()
        || tens_value(t).is_some()
        || matches!(t, "hundred" | "thousand" | "million" | "half" | "halves")
        || fraction_denominator(t).is_some()
}

/// Parse the maximal number starting at `toks[start]`.
/// Returns (value, next_index). Handles digit tokens, English
/// number words up to millions, "point" decimals, simple
/// fractions ("three quarters"), and leading minus/negative.
fn parse_number_at(toks: &[String], start: usize) -> Option<(f64, usize)> {
    let mut i = start;
    let mut neg = false;
    if i < toks.len() && matches!(toks[i].as_str(), "minus" | "negative") {
        // Only a sign if a number actually follows.
        if i + 1 < toks.len() && is_number_start(&toks[i + 1]) {
            neg = true;
            i += 1;
        }
    }
    if i >= toks.len() {
        return None;
    }

    // Digit token (optionally followed by word decimal "point five").
    if let Some(v) = parse_digit_token(&toks[i]) {
        let mut value = v;
        let mut j = i + 1;
        if j < toks.len() && toks[j] == "point" {
            if let Some((frac, k)) = parse_decimal_words(toks, j + 1) {
                value += frac;
                j = k;
            }
        }
        return Some((if neg { -value } else { value }, j));
    }

    // "a hundred" / "a half" style: article as one before a scale/fraction.
    let article_one = matches!(toks[i].as_str(), "a" | "an")
        && i + 1 < toks.len()
        && (matches!(toks[i + 1].as_str(), "hundred" | "thousand" | "million")
            || fraction_denominator(&toks[i + 1]).is_some());

    // Bare fraction word: "half" = 0.5.
    if !article_one {
        if let Some(den) = fraction_denominator(&toks[i]) {
            if matches!(toks[i].as_str(), "half" | "halves") {
                return Some((if neg { -0.5 } else { 0.5 }, i + 1));
            }
            let _ = den;
        }
    }

    let mut total = 0.0f64;
    let mut current = 0.0f64;
    let mut seen = false;
    let mut j = i;
    if article_one {
        current = 1.0;
        seen = true;
        j += 1;
    }
    while j < toks.len() {
        let w = toks[j].as_str();
        if let Some(v) = unit_value(w) {
            current += v;
            seen = true;
            j += 1;
        } else if let Some(v) = tens_value(w) {
            current += v;
            seen = true;
            j += 1;
        } else if w == "hundred" {
            if !seen {
                return None;
            }
            current = if current == 0.0 { 100.0 } else { current * 100.0 };
            j += 1;
        } else if w == "thousand" || w == "million" {
            if !seen {
                return None;
            }
            let scale = if w == "thousand" { 1_000.0 } else { 1_000_000.0 };
            total += (if current == 0.0 { 1.0 } else { current }) * scale;
            current = 0.0;
            j += 1;
        } else if w == "and" && seen {
            j += 1; // filler inside a number: "two hundred and fifty"
        } else {
            break;
        }
    }
    if !seen {
        return None;
    }
    let mut value = total + current;

    // Decimal point in words: "three point five".
    if j < toks.len() && toks[j] == "point" {
        if let Some((frac, k)) = parse_decimal_words(toks, j + 1) {
            value += frac;
            j = k;
        }
    }
    // Fraction suffix: "three quarters" = 3 × 1/4.
    if j < toks.len() {
        if let Some(den) = fraction_denominator(&toks[j]) {
            value *= 1.0 / den;
            j += 1;
        }
    }
    Some((if neg { -value } else { value }, j))
}

/// Parse ".digits" after the word "point": single-digit words or
/// digit tokens ("five", "25", "five zero").
fn parse_decimal_words(toks: &[String], start: usize) -> Option<(f64, usize)> {
    let mut digits = String::new();
    let mut j = start;
    while j < toks.len() {
        let w = toks[j].as_str();
        if let Some(v) = unit_value(w) {
            if v > 9.0 {
                break;
            }
            digits.push_str(&(v as i64).to_string());
            j += 1;
        } else if let Some(v) = parse_digit_token(w) {
            if v.fract() != 0.0 || v < 0.0 {
                break;
            }
            digits.push_str(&(v as i64).to_string());
            j += 1;
        } else {
            break;
        }
    }
    if digits.is_empty() {
        return None;
    }
    let frac: f64 = format!("0.{}", digits).parse().ok()?;
    Some((frac, j))
}

/// First number at or after token `start`.
fn next_number_from(toks: &[String], start: usize) -> Option<(f64, usize)> {
    let mut i = start;
    while i < toks.len() {
        if let Some(r) = parse_number_at(toks, i) {
            return Some(r);
        }
        i += 1;
    }
    None
}

/// Value of the first number following `keyword`.
fn number_after(toks: &[String], keyword: &str) -> Option<f64> {
    let idx = toks.iter().position(|t| t == keyword)?;
    next_number_from(toks, idx + 1).map(|(v, _)| v)
}

/// Number after `keyword`, preferring the "<keyword> ... is <n>"
/// form so "sum of two numbers is 20" yields 20, not 2.
fn number_after_is(toks: &[String], keyword: &str) -> Option<f64> {
    let idx = toks.iter().position(|t| t == keyword)?;
    let mut i = idx + 1;
    while i < toks.len() && i <= idx + 6 {
        if toks[i] == "is" || toks[i] == "equals" {
            if let Some((v, _)) = next_number_from(toks, i + 1) {
                return Some(v);
            }
        }
        i += 1;
    }
    next_number_from(toks, idx + 1).map(|(v, _)| v)
}

/// All numbers appearing in the token stream, in order.
fn all_numbers(toks: &[String]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        match parse_number_at(toks, i) {
            Some((v, next)) => {
                out.push(v);
                i = next;
            }
            None => i += 1,
        }
    }
    out
}

/// Numbers pairs as (end_index, value) — for "value ending right
/// before token k" lookups (age problems).
fn numbers_with_end(toks: &[String]) -> Vec<(usize, f64)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        match parse_number_at(toks, i) {
            Some((v, next)) => {
                out.push((next, v));
                i = next;
            }
            None => i += 1,
        }
    }
    out
}

fn as_int(x: f64) -> Option<i64> {
    if x.fract() == 0.0 && x.abs() < 9.0e15 {
        Some(x as i64)
    } else {
        None
    }
}

/// Compact number formatting: integers plain, else up to 6dp trimmed.
fn fmt_num(x: f64) -> String {
    if !x.is_finite() {
        return "a very large number".to_string();
    }
    if x.fract() == 0.0 && x.abs() < 1e15 {
        return format!("{}", x as i64);
    }
    let mut s = format!("{:.6}", x);
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    if s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

// ---------------------------------------------------------------------------
// Date arithmetic (Howard Hinnant's civil calendar algorithms)
// ---------------------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn today_days() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86400) as i64)
        .unwrap_or(0)
}

const MONTHS: &[(&str, u32)] = &[
    ("january", 1), ("february", 2), ("march", 3), ("april", 4), ("may", 5),
    ("june", 6), ("july", 7), ("august", 8), ("september", 9), ("october", 10),
    ("november", 11), ("december", 12),
    ("jan", 1), ("feb", 2), ("mar", 3), ("apr", 4), ("jun", 6), ("jul", 7),
    ("aug", 8), ("sep", 9), ("sept", 9), ("oct", 10), ("nov", 11), ("dec", 12),
];

fn month_number(w: &str) -> Option<u32> {
    MONTHS.iter().find(|(n, _)| *n == w).map(|(_, m)| *m)
}

const MONTH_NAMES: &[&str] = &[
    "", "January", "February", "March", "April", "May", "June", "July",
    "August", "September", "October", "November", "December",
];

const WEEKDAYS: &[&str] = &[
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
];

fn weekday_name(days: i64) -> &'static str {
    // Day 0 = 1970-01-01 = Thursday; with Sunday=0 offset +4.
    let idx = (((days % 7) + 7) % 7 + 4) % 7;
    WEEKDAYS[idx as usize]
}

/// Find explicit dates in the token stream: ISO "2026-12-25",
/// "25 december 2026", or "december 25 2026".
fn find_dates(toks: &[String]) -> Vec<(i64, u32, u32)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let t = &toks[i];
        // ISO date token.
        let iso_parts: Vec<&str> = t.split('-').collect();
        if iso_parts.len() == 3
            && iso_parts[0].len() == 4
            && iso_parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        {
            let y: i64 = iso_parts[0].parse().unwrap_or(0);
            let m: u32 = iso_parts[1].parse().unwrap_or(0);
            let d: u32 = iso_parts[2].parse().unwrap_or(0);
            if (1..=12).contains(&m) && (1..=31).contains(&d) {
                out.push((y, m, d));
                i += 1;
                continue;
            }
        }
        // Month-name dates.
        if let Some(m) = month_number(t) {
            // "december 25 2026"
            if i + 2 < toks.len() {
                if let (Some((d, e1)), Some((y, _))) =
                    (parse_number_at(toks, i + 1), parse_number_at(toks, i + 2))
                {
                    if e1 == i + 2 {
                        if let (Some(d), Some(y)) = (as_int(d), as_int(y)) {
                            if (1..=31).contains(&d) && (1000..=9999).contains(&y) {
                                out.push((y, m, d as u32));
                                i += 3;
                                continue;
                            }
                        }
                    }
                }
            }
            // "25 december 2026" — month checked at i, day before.
            if i >= 1 && i + 1 < toks.len() {
                if let (Some((d, e0)), Some((y, _))) =
                    (parse_number_at(toks, i - 1), parse_number_at(toks, i + 1))
                {
                    if e0 == i {
                        if let (Some(d), Some(y)) = (as_int(d), as_int(y)) {
                            if (1..=31).contains(&d) && (1000..=9999).contains(&y) {
                                out.push((y, m, d as u32));
                                i += 2;
                                continue;
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    out
}

fn date_math_answer(toks: &[String]) -> Option<String> {
    let dates = find_dates(toks);

    if has(toks, "between") && dates.len() >= 2 {
        let (y1, m1, d1) = dates[0];
        let (y2, m2, d2) = dates[1];
        let diff = (days_from_civil(y2, m2 as i64, d2 as i64)
            - days_from_civil(y1, m1 as i64, d1 as i64))
            .abs();
        return Some(format!(
            "There are {} days between {} {} {} and {} {} {}.",
            diff,
            d1,
            MONTH_NAMES[m1 as usize],
            y1,
            d2,
            MONTH_NAMES[m2 as usize],
            y2
        ));
    }

    let wants_weekday = has(toks, "weekday")
        || (has(toks, "day") && has(toks, "week"))
        || toks.iter().any(|t| t == "weekday");
    if wants_weekday && !dates.is_empty() {
        let (y, m, d) = dates[0];
        let days = days_from_civil(y, m as i64, d as i64);
        return Some(format!(
            "{} {} {} was a {}.",
            d,
            MONTH_NAMES[m as usize],
            y,
            weekday_name(days)
        ));
    }

    // "100 days from today" / "in 100 days" / "100 days ago".
    if has(toks, "today") || has(toks, "now") {
        if let Some(n) = number_after(toks, "in").filter(|_| has(toks, "in")) {
            if has(toks, "days") || has(toks, "day") {
                let (y, m, d) = civil_from_days(today_days() + n as i64);
                return Some(format!(
                    "{} days from today is {} {}, {} (a {}).",
                    fmt_num(n),
                    d,
                    MONTH_NAMES[m as usize],
                    y,
                    weekday_name(today_days() + n as i64)
                ));
            }
        }
        if has(toks, "ago") {
            if let Some(n) = all_numbers(toks).into_iter().find(|v| as_int(*v).is_some()) {
                let (y, m, d) = civil_from_days(today_days() - n as i64);
                return Some(format!(
                    "{} days ago was {} {}, {} (a {}).",
                    fmt_num(n),
                    d,
                    MONTH_NAMES[m as usize],
                    y,
                    weekday_name(today_days() - n as i64)
                ));
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Unit conversions with values: "convert 5 miles to kilometres"
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Dim {
    Length,
    Mass,
    Time,
    Volume,
    Temperature,
}

struct UnitDef {
    words: &'static [&'static str],
    dim: Dim,
    /// Factor to the dimension's base unit (m, kg, s, L); unused for temperature.
    factor: f64,
}

const UNITS: &[UnitDef] = &[
    // Length (metres)
    UnitDef { words: &["meters", "meter", "metres", "metre", "m"], dim: Dim::Length, factor: 1.0 },
    UnitDef { words: &["kilometers", "kilometres", "kilometer", "kilometre", "km"], dim: Dim::Length, factor: 1000.0 },
    UnitDef { words: &["centimeters", "centimetres", "centimeter", "centimetre", "cm"], dim: Dim::Length, factor: 0.01 },
    UnitDef { words: &["millimeters", "millimetres", "millimeter", "millimetre", "mm"], dim: Dim::Length, factor: 0.001 },
    UnitDef { words: &["miles", "mile"], dim: Dim::Length, factor: 1609.344 },
    UnitDef { words: &["yards", "yard"], dim: Dim::Length, factor: 0.9144 },
    UnitDef { words: &["feet", "foot", "ft"], dim: Dim::Length, factor: 0.3048 },
    UnitDef { words: &["inches", "inch", "in"], dim: Dim::Length, factor: 0.0254 },
    // Mass (kilograms)
    UnitDef { words: &["kilograms", "kilogram", "kilogrammes", "kg"], dim: Dim::Mass, factor: 1.0 },
    UnitDef { words: &["grams", "gram", "grammes", "g"], dim: Dim::Mass, factor: 0.001 },
    UnitDef { words: &["pounds", "pound", "lbs", "lb"], dim: Dim::Mass, factor: 0.45359237 },
    UnitDef { words: &["ounces", "ounce", "oz"], dim: Dim::Mass, factor: 0.028349523125 },
    UnitDef { words: &["tons", "tonne", "tonnes", "ton"], dim: Dim::Mass, factor: 1000.0 },
    // Time (seconds)
    UnitDef { words: &["seconds", "second", "sec", "secs", "s"], dim: Dim::Time, factor: 1.0 },
    UnitDef { words: &["minutes", "minute", "mins", "min"], dim: Dim::Time, factor: 60.0 },
    UnitDef { words: &["hours", "hour", "hrs", "hr", "h"], dim: Dim::Time, factor: 3600.0 },
    UnitDef { words: &["days", "day"], dim: Dim::Time, factor: 86400.0 },
    UnitDef { words: &["weeks", "week"], dim: Dim::Time, factor: 604800.0 },
    // Volume (litres)
    UnitDef { words: &["liters", "litres", "liter", "litre", "l"], dim: Dim::Volume, factor: 1.0 },
    UnitDef { words: &["milliliters", "millilitres", "milliliter", "millilitre", "ml"], dim: Dim::Volume, factor: 0.001 },
    UnitDef { words: &["gallons", "gallon"], dim: Dim::Volume, factor: 3.785411784 },
    UnitDef { words: &["pints", "pint"], dim: Dim::Volume, factor: 0.473176473 },
    UnitDef { words: &["cups", "cup"], dim: Dim::Volume, factor: 0.2365882365 },
    // Temperature (special-cased)
    UnitDef { words: &["celsius", "centigrade"], dim: Dim::Temperature, factor: 0.0 },
    UnitDef { words: &["fahrenheit"], dim: Dim::Temperature, factor: 0.0 },
    UnitDef { words: &["kelvin"], dim: Dim::Temperature, factor: 0.0 },
];

fn find_unit(toks: &[String], w: &str) -> Option<&'static UnitDef> {
    UNITS.iter().find(|u| u.words.contains(&w))
}

fn unit_at(toks: &[String], i: usize) -> Option<&'static UnitDef> {
    if i < toks.len() {
        // Skip an optional "degrees" before a temperature word.
        if toks[i] == "degrees" && i + 1 < toks.len() {
            return find_unit(toks, &toks[i + 1]);
        }
        find_unit(toks, &toks[i])
    } else {
        None
    }
}

fn convert_temperature(v: f64, from: &str, to: &str) -> f64 {
    let kelvin = match from {
        "kelvin" => v,
        "celsius" | "centigrade" => v + 273.15,
        _ => (v - 32.0) * 5.0 / 9.0 + 273.15, // fahrenheit
    };
    match to {
        "kelvin" => kelvin,
        "celsius" | "centigrade" => kelvin - 273.15,
        _ => (kelvin - 273.15) * 9.0 / 5.0 + 32.0,
    }
}

fn conversion_value_answer(toks: &[String]) -> Option<String> {
    let wants_convert = has(toks, "convert") || has(toks, "conversion");
    // Find: <number> <unitA> (to|in) <unitB>
    let mut i = 0;
    while i < toks.len() {
        let (value, next) = match parse_number_at(toks, i) {
            Some(r) => r,
            None => {
                i += 1;
                continue;
            }
        };
        let ua = unit_at(toks, next);
        if let Some(ua) = ua {
            let mut j = next;
            if toks[j] == "degrees" {
                j += 1;
            }
            j += 1; // step over the source unit word itself
            if j < toks.len() && (toks[j] == "to" || toks[j] == "in" || toks[j] == "into") {
                if let Some(ub) = unit_at(toks, j + 1) {
                    let name_a = if ua.dim == Dim::Temperature {
                        toks[j - 1].clone()
                    } else {
                        toks[next].clone()
                    };
                    let result = if ua.dim == Dim::Temperature && ub.dim == Dim::Temperature {
                        let to_word = if toks[j + 1] == "degrees" {
                            toks[j + 2].clone()
                        } else {
                            toks[j + 1].clone()
                        };
                        convert_temperature(value, &name_a, &to_word)
                    } else if ua.dim == ub.dim {
                        value * ua.factor / ub.factor
                    } else {
                        return Some(format!(
                            "I can't convert {} to {} — they're different kinds of units.",
                            toks[next], toks[j + 1]
                        ));
                    };
                    let to_name = if toks[j + 1] == "degrees" {
                        toks[j + 2].clone()
                    } else {
                        toks[j + 1].clone()
                    };
                    return Some(format!(
                        "{} {} = {} {}.",
                        fmt_num(value),
                        toks[next],
                        fmt_num(result),
                        to_name
                    ));
                }
            }
        }
        if !wants_convert && ua.is_none() {
            // Keep scanning for a conversion pattern even without
            // the word "convert" ("5 miles in kilometres").
        }
        i = next.max(i + 1);
    }
    None
}

// ---------------------------------------------------------------------------
// Number theory: primes, gcd/lcm, factorial, fibonacci, factors
// ---------------------------------------------------------------------------

fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n % 2 == 0 {
        return n == 2;
    }
    let mut d = 3u64;
    while d.saturating_mul(d) <= n {
        if n % d == 0 {
            return false;
        }
        d += 2;
    }
    true
}

fn smallest_factor(n: u64) -> Option<u64> {
    if n < 2 {
        return None;
    }
    if n % 2 == 0 {
        return Some(2);
    }
    let mut d = 3u64;
    while d.saturating_mul(d) <= n {
        if n % d == 0 {
            return Some(d);
        }
        d += 2;
    }
    None
}

fn gcd_i64(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a
}

fn int_numbers(toks: &[String]) -> Vec<i64> {
    all_numbers(toks).iter().filter_map(|v| as_int(*v)).collect()
}

fn number_theory_answer(toks: &[String]) -> Option<String> {
    let text_has = |w: &str| has(toks, w);

    // Trailing zeros in n! (Legendre's formula).
    if text_has("trailing") && (text_has("zeros") || text_has("zeroes")) {
        if let Some(n) = all_numbers(toks)
            .into_iter()
            .find_map(|v| as_int(v).filter(|x| *x >= 0))
        {
            let mut count: i64 = 0;
            let mut p: i64 = 5;
            while p <= n {
                count += n / p;
                match p.checked_mul(5) {
                    Some(v) => p = v,
                    None => break,
                }
            }
            return Some(format!(
                "{}! has trailing zeros = {} (Legendre: floor({}/5) + floor({}/25) + ...).",
                n, count, n, n
            ));
        }
        return None;
    }

    // Euler's totient phi(n).
    if text_has("totient") {
        if let Some(n) = all_numbers(toks)
            .into_iter()
            .find_map(|v| as_int(v).filter(|x| *x >= 1))
        {
            let mut result = n;
            let mut m = n;
            let mut d: i64 = 2;
            while d.saturating_mul(d) <= m {
                if m % d == 0 {
                    while m % d == 0 {
                        m /= d;
                    }
                    result -= result / d;
                }
                d += 1;
            }
            if m > 1 {
                result -= result / m;
            }
            return Some(format!("phi({}) = {} (Euler totient).", n, result));
        }
        return None;
    }

    // Sum of digits.
    if (text_has("digit") || text_has("digits")) && (text_has("sum") || text_has("add")) {
        if let Some(n) = all_numbers(toks).into_iter().find_map(|v| as_int(v)) {
            let sum: i64 = n
                .unsigned_abs()
                .to_string()
                .chars()
                .filter_map(|c| c.to_digit(10))
                .map(|d| d as i64)
                .sum();
            return Some(format!("The sum of digits of {} is = {}.", n, sum));
        }
        return None;
    }

    // Factorial: "factorial of 10", "10 factorial", "10!"
    let bang = toks
        .iter()
        .find_map(|t| t.strip_suffix('!'))
        .and_then(parse_digit_token);
    if text_has("factorial") || bang.is_some() {
        let n = bang.or_else(|| number_after(toks, "of")).or_else(|| {
            all_numbers(toks).into_iter().find(|v| as_int(*v).is_some())
        })?;
        let n = as_int(n)?;
        if !(0..=170).contains(&n) {
            return Some("That factorial is too large for me to compute exactly.".to_string());
        }
        if n <= 34 {
            let mut acc: u128 = 1;
            for k in 2..=n as u128 {
                acc *= k;
            }
            return Some(format!("{}! = {}", n, acc));
        }
        let mut acc = 1.0f64;
        for k in 2..=n {
            acc *= k as f64;
        }
        return Some(format!("{}! ≈ {:.6e}", n, acc));
    }

    // Fibonacci.
    if text_has("fibonacci") {
        let n = number_after(toks, "fibonacci")
            .or_else(|| all_numbers(toks).into_iter().next())?;
        let n = as_int(n)?;
        if !(0..=180).contains(&n) {
            return Some("That index is too large for an exact Fibonacci number.".to_string());
        }
        let (mut a, mut b): (u128, u128) = (0, 1);
        for _ in 0..n {
            let c = a + b;
            a = b;
            b = c;
        }
        return Some(format!(
            "Fibonacci({}) = {} (with F(0) = 0, F(1) = 1).",
            n, a
        ));
    }

    // Divisor count and sum: "number of divisors of 36".
    if text_has("divisors") {
        if let Some(n) = all_numbers(toks)
            .into_iter()
            .find_map(|v| as_int(v).filter(|x| *x > 0))
        {
            let mut divs: Vec<i64> = Vec::new();
            let mut d: i64 = 1;
            while d.saturating_mul(d) <= n {
                if n % d == 0 {
                    divs.push(d);
                    if d != n / d {
                        divs.push(n / d);
                    }
                }
                d += 1;
            }
            let sum: i64 = divs.iter().sum();
            return Some(format!(
                "{} has number of divisors = {}, and their sum = {}.",
                n,
                divs.len(),
                sum
            ));
        }
        return None;
    }

    // Factors list.
    if text_has("factors") || text_has("factorise") || text_has("factorize") {
        let n = number_after(toks, "of").or_else(|| all_numbers(toks).into_iter().next())?;
        let n = as_int(n)?;
        if n <= 0 {
            return None;
        }
        let mut divs = Vec::new();
        let mut d = 1i64;
        while d.saturating_mul(d) <= n {
            if n % d == 0 {
                divs.push(d);
                if d != n / d {
                    divs.push(n / d);
                }
            }
            d += 1;
        }
        divs.sort_unstable();
        let list: Vec<String> = divs.iter().map(|v| v.to_string()).collect();
        return Some(format!(
            "The factors of {} are: {}.",
            n,
            list.join(", ")
        ));
    }

    // GCD / LCM.
    if text_has("gcd")
        || text_has("greatest") && text_has("divisor")
        || text_has("highest") && text_has("factor")
    {
        let ns = int_numbers(toks);
        if ns.len() >= 2 {
            let g = ns[1..].iter().fold(ns[0], |acc, &v| gcd_i64(acc, v));
            let list: Vec<String> = ns.iter().map(|v| v.to_string()).collect();
            return Some(format!("gcd({}) = {}.", list.join(", "), g));
        }
        return None;
    }
    if text_has("lcm") || (text_has("least") && text_has("multiple")) {
        let ns = int_numbers(toks);
        if ns.len() >= 2 && ns.iter().all(|&v| v != 0) {
            let mut l: i128 = (ns[0] as i128).abs();
            for &v in &ns[1..] {
                let vv = (v as i128).abs();
                let (mut a, mut b) = (l, vv);
                while b != 0 {
                    let t = a % b;
                    a = b;
                    b = t;
                }
                let g = a.max(1);
                l = l / g * vv;
            }
            let list: Vec<String> = ns.iter().map(|v| v.to_string()).collect();
            return Some(format!("lcm({}) = {}.", list.join(", "), l));
        }
        return None;
    }

    // Prime-factor extremes: "greatest prime factor of 84".
    if text_has("prime") && text_has("factor") {
        if let Some(n) = all_numbers(toks)
            .into_iter()
            .find_map(|v| as_int(v).filter(|x| *x > 1))
        {
            let mut m = n as u64;
            let mut largest: u64 = 1;
            let mut smallest: u64 = 0;
            let mut d: u64 = 2;
            while d.saturating_mul(d) <= m {
                if m % d == 0 {
                    if smallest == 0 {
                        smallest = d;
                    }
                    largest = d;
                    while m % d == 0 {
                        m /= d;
                    }
                }
                d += 1;
            }
            if m > 1 {
                if smallest == 0 {
                    smallest = m;
                }
                largest = m;
            }
            if text_has("smallest") || text_has("least") {
                return Some(format!(
                    "The smallest prime factor of {} is = {}.",
                    n, smallest
                ));
            }
            return Some(format!(
                "The largest prime factor of {} is = {}.",
                n, largest
            ));
        }
        return None;
    }

    // Prime sums/counts over a range: "sum of primes between 1 and 20",
    // "how many prime numbers are between 1 and 50".
    if (text_has("prime") || text_has("primes")) && text_has("between") {
        let ns = int_numbers(toks);
        if ns.len() >= 2 {
            let (lo, hi) = (ns[0].min(ns[1]), ns[0].max(ns[1]));
            let primes: Vec<i64> = (lo..=hi)
                .filter(|&v| v >= 2 && is_prime(v as u64))
                .collect();
            if text_has("sum") {
                let s: i64 = primes.iter().sum();
                return Some(format!(
                    "Sum of primes between {} and {} = {}.",
                    lo, hi, s
                ));
            }
            if text_has("how") || text_has("many") || text_has("count") {
                return Some(format!(
                    "There are {} prime numbers between {} and {} (= {}).",
                    primes.len(),
                    lo,
                    hi,
                    primes.len()
                ));
            }
        }
    }

    // Perfect numbers: proper divisors sum to n.
    if text_has("perfect") && text_has("number") && !text_has("square") {
        if let Some(n) = all_numbers(toks)
            .into_iter()
            .find_map(|v| as_int(v).filter(|x| *x > 0))
        {
            let mut s: i64 = 0;
            let mut d: i64 = 1;
            while d.saturating_mul(d) <= n {
                if n % d == 0 {
                    s += d;
                    if d != n / d && n / d != n {
                        s += n / d;
                    }
                }
                d += 1;
            }
            if s == n {
                return Some(format!(
                    "{} is a perfect number (its proper divisors sum to {}).",
                    n, s
                ));
            }
            return Some(format!(
                "{} is not a perfect number (its proper divisors sum to {}).",
                n, s
            ));
        }
        return None;
    }

    // Primes.
    if text_has("prime") {
        // next / previous prime
        if text_has("next") || text_has("after") {
            if let Some(n) = all_numbers(toks).into_iter().find_map(|v| as_int(v).filter(|x| *x >= 0)) {
                let mut c = (n as u64) + 1;
                while !is_prime(c) {
                    c += 1;
                }
                return Some(format!("The next prime after {} is {}.", n, c));
            }
        }
        if text_has("previous") || text_has("before") {
            if let Some(n) = all_numbers(toks).into_iter().find_map(|v| as_int(v).filter(|x| *x > 2)) {
                let mut c = (n as u64) - 1;
                while !is_prime(c) {
                    c -= 1;
                }
                return Some(format!("The previous prime before {} is {}.", n, c));
            }
        }
        // Largest prime less than n.
        if text_has("less") || text_has("under") || text_has("below") {
            if let Some(n) = all_numbers(toks)
                .into_iter()
                .find_map(|v| as_int(v).filter(|x| *x > 2))
            {
                let mut c = (n as u64) - 1;
                while !is_prime(c) {
                    c -= 1;
                }
                return Some(format!("The largest prime less than {} is {}.", n, c));
            }
        }
        // nth prime: "5th prime", "the 5th prime number is"
        for t in toks {
            let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty()
                && digits.len() < t.len()
                && matches!(&t[digits.len()..], "st" | "nd" | "rd" | "th")
            {
                if let Ok(n) = digits.parse::<u64>() {
                    if (1..=100_000).contains(&n) {
                        let mut count = 0u64;
                        let mut c = 2u64;
                        while count < n {
                            if is_prime(c) {
                                count += 1;
                                if count == n {
                                    break;
                                }
                            }
                            c += 1;
                        }
                        return Some(format!("The {}th prime number is {}.", n, c));
                    }
                }
            }
        }
        // is N prime?
        if let Some(n) = all_numbers(toks).into_iter().find_map(|v| as_int(v).filter(|x| *x >= 0)) {
            let nu = n as u64;
            if is_prime(nu) {
                return Some(format!("{} is a prime number.", n));
            }
            return Some(match smallest_factor(nu) {
                Some(f) => format!(
                    "{} is not prime ({} × {} = {}).",
                    n,
                    f,
                    nu / f,
                    nu
                ),
                None => format!("{} is not prime.", n),
            });
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Statistics: mean / median / mode / range / standard deviation
// ---------------------------------------------------------------------------

fn statistics_answer(toks: &[String]) -> Option<String> {
    // "Range" in a projectile question is physics, not a statistic.
    if has(toks, "projectile") {
        return None;
    }
    // Weighted average: "weighted average of 80 with weight 2 and 90 with weight 3".
    if has(toks, "weighted") && has(toks, "average") {
        let mut sum = 0.0f64;
        let mut wsum = 0.0f64;
        let mut pairs = 0usize;
        for (i, t) in toks.iter().enumerate() {
            if t == "weight" || t == "weights" {
                let w = next_number_from(toks, i + 1).map(|(v, _)| v);
                let v = numbers_with_end(toks)
                    .into_iter()
                    .rev()
                    .find(|(e, _)| *e <= i)
                    .map(|(_, val)| val);
                if let (Some(w), Some(v)) = (w, v) {
                    sum += v * w;
                    wsum += w;
                    pairs += 1;
                }
            }
        }
        if pairs >= 2 && wsum != 0.0 {
            return Some(format!(
                "The weighted average = {}.",
                fmt_num(sum / wsum)
            ));
        }
        return None;
    }
    // Inclusion-exclusion: "25 study math, 20 study physics, 10 study
    // both — how many study either?"
    if has(toks, "both") && has(toks, "either") {
        let ns = int_numbers(toks);
        if ns.len() >= 4 {
            let (a, b, both) = (ns[1], ns[2], ns[3]);
            return Some(format!(
                "either = {} + {} \u{2212} {} = {}.",
                a,
                b,
                both,
                a + b - both
            ));
        } else if ns.len() == 3 {
            let (a, b, both) = (ns[0], ns[1], ns[2]);
            return Some(format!(
                "either = {} + {} \u{2212} {} = {}.",
                a,
                b,
                both,
                a + b - both
            ));
        }
        return None;
    }
    // Z-score: "z-score of a value of 80 when the mean is 70..."
    if has(toks, "z-score") || (has(toks, "z") && has(toks, "score")) {
        let value = number_after(toks, "value").or_else(|| all_numbers(toks).into_iter().next());
        let mean = number_after(toks, "mean");
        let sd = number_after(toks, "deviation");
        if let (Some(x), Some(mu), Some(sd)) = (value, mean, sd) {
            if sd != 0.0 {
                let z = (x - mu) / sd;
                return Some(format!(
                    "z = ({} \u{2212} {}) / {} = {}.",
                    fmt_num(x),
                    fmt_num(mu),
                    fmt_num(sd),
                    fmt_num(z)
                ));
            }
        }
        return None;
    }
    // Geometric / harmonic mean (before the plain "mean" kind below).
    if has(toks, "geometric") && has(toks, "mean") {
        let data: Vec<f64> = all_numbers(toks).into_iter().filter(|v| *v > 0.0).collect();
        if data.len() >= 2 {
            let g = (data.iter().map(|v| v.ln()).sum::<f64>() / data.len() as f64).exp();
            return Some(format!("geometric mean = {}.", fmt_num(g)));
        }
        return None;
    }
    if has(toks, "harmonic") && has(toks, "mean") {
        let data: Vec<f64> = all_numbers(toks).into_iter().filter(|v| *v != 0.0).collect();
        if data.len() >= 2 {
            let h = data.len() as f64 / data.iter().map(|v| 1.0 / v).sum::<f64>();
            return Some(format!("harmonic mean = {}.", fmt_num(h)));
        }
        return None;
    }
    let kind = ["mean", "median", "mode", "range", "variance"]
        .iter()
        .find(|k| has(toks, k))
        .copied()
        .or_else(|| {
            if has(toks, "standard") && has(toks, "deviation") {
                Some("standard deviation")
            } else {
                None
            }
        })?;
    if !has(toks, "of") && kind != "standard deviation" {
        return None;
    }
    let mut data = all_numbers(toks);
    if data.is_empty() {
        return None;
    }
    data.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = data.len() as f64;
    let mean = data.iter().sum::<f64>() / n;
    let result = match kind {
        "mean" => format!("The mean is {}.", fmt_num(mean)),
        "median" => {
            let mid = data.len() / 2;
            let med = if data.len() % 2 == 1 {
                data[mid]
            } else {
                (data[mid - 1] + data[mid]) / 2.0
            };
            format!("The median is {}.", fmt_num(med))
        }
        "mode" => {
            let mut best: Vec<f64> = Vec::new();
            let mut best_count = 0usize;
            let mut i = 0;
            while i < data.len() {
                let mut j = i + 1;
                while j < data.len() && data[j] == data[i] {
                    j += 1;
                }
                let count = j - i;
                if count > best_count {
                    best_count = count;
                    best = vec![data[i]];
                } else if count == best_count {
                    best.push(data[i]);
                }
                i = j;
            }
            if best_count <= 1 {
                "There is no mode (every value occurs once).".to_string()
            } else {
                let list: Vec<String> = best.iter().map(|v| fmt_num(*v)).collect();
                format!("The mode is {} (occurs {} times).", list.join(", "), best_count)
            }
        }
        "range" => format!(
            "The range is {} (from {} to {}).",
            fmt_num(data.last().unwrap() - data.first().unwrap()),
            fmt_num(*data.first().unwrap()),
            fmt_num(*data.last().unwrap())
        ),
        "variance" => {
            let var = data.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
            format!("The (population) variance is {}.", fmt_num(var))
        }
        _ => {
            let var = data.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
            format!(
                "The (population) standard deviation is {}.",
                fmt_num(var.sqrt())
            )
        }
    };
    Some(result)
}

// ---------------------------------------------------------------------------
// Combinatorics & simple probability
// ---------------------------------------------------------------------------

fn choose_count(n: i64, k: i64) -> Option<String> {
    if k < 0 || k > n || n < 0 || n > 1000 {
        return None;
    }
    let k = k.min(n - k);
    let mut acc: u128 = 1;
    for i in 0..k {
        acc = acc.checked_mul((n - i) as u128)? / (i as u128 + 1);
    }
    Some(acc.to_string())
}

fn permute_count(n: i64, k: i64) -> Option<String> {
    if k < 0 || k > n || n < 0 || n > 1000 {
        return None;
    }
    let mut acc: u128 = 1;
    for i in 0..k {
        acc = acc.checked_mul((n - i) as u128)?;
    }
    Some(acc.to_string())
}

/// Parse "<k> from <n>" patterns after a keyword, or "<n> ..." fallback.
fn from_pattern(toks: &[String], keyword: &str) -> Option<(i64, i64)> {
    let idx = toks.iter().position(|t| t == keyword)?;
    let mut nums: Vec<(usize, i64)> = Vec::new(); // (end_idx, value)
    let mut i = idx + 1;
    while i < toks.len() && nums.len() < 2 {
        match parse_number_at(toks, i) {
            Some((v, next)) => {
                if let Some(iv) = as_int(v) {
                    nums.push((next, iv));
                }
                i = next;
            }
            None => {
                // After the first number, only "from" may intervene.
                if !nums.is_empty() && toks[i] != "from" {
                    break;
                }
                i += 1;
            }
        }
    }
    if nums.len() < 2 {
        return None;
    }
    // Only the "choose k from n" form: token after first number is "from".
    let after_first = nums[0].0;
    if after_first < toks.len() && toks[after_first] == "from" {
        Some((nums[0].1, nums[1].1))
    } else {
        None
    }
}

fn combinatorics_answer(toks: &[String]) -> Option<String> {
    // Probability of heads / dice roll.
    if has(toks, "probability")
        || ((has(toks, "die") || has(toks, "dice")) && has(toks, "expected"))
        || ((has(toks, "die") || has(toks, "dice")) && has(toks, "variance"))
    {
        // Both heads: "probability of getting both heads when flipping two coins".
        if has(toks, "both") && has(toks, "heads") {
            let n = all_numbers(toks)
                .into_iter()
                .find_map(|v| as_int(v).filter(|x| (1..=50).contains(x)))
                .unwrap_or(2);
            let prob = 0.5f64.powi(n as i32);
            return Some(format!("P = (1/2)^{} = {}.", n, fmt_num(prob)));
        }
        // Marbles: "4 red marbles and 6 blue marbles, probability of red".
        if has(toks, "marbles") || has(toks, "marble") {
            let reds = toks
                .iter()
                .position(|t| t == "red")
                .and_then(|i| value_ending_before(toks, i));
            let blues = toks
                .iter()
                .position(|t| t == "blue")
                .and_then(|i| value_ending_before(toks, i));
            if let (Some(r), Some(b)) = (reds, blues) {
                let total = r + b;
                if total > 0.0 {
                    return Some(format!(
                        "P(red) = {}/{} = {}.",
                        fmt_num(r),
                        fmt_num(total),
                        fmt_num(r / total)
                    ));
                }
            }
            return None;
        }
        // Two-dice sum: "probability that two dice sum to 7".
        if has(toks, "dice") && has(toks, "sum") {
            if let Some(t) = number_after(toks, "sum")
                .and_then(as_int)
                .filter(|x| (2..=12).contains(x))
            {
                let ways = 6 - (t - 7).abs();
                let g = gcd_i64(ways, 36);
                let prob = ways as f64 / 36.0;
                return Some(format!(
                    "There are {} of 36 outcomes with sum {}: P = {}/36 = {}/{} \u{2248} {}.",
                    ways,
                    t,
                    ways,
                    ways / g,
                    36 / g,
                    fmt_num(prob)
                ));
            }
            return None;
        }
        // At least one head in n flips.
        if has(toks, "least") && (has(toks, "heads") || has(toks, "head")) {
            if let Some(n) = number_after(toks, "in")
                .and_then(as_int)
                .filter(|x| (1..=1000).contains(x))
                .or_else(|| {
                    all_numbers(toks)
                        .into_iter()
                        .find_map(|v| as_int(v).filter(|x| (1..=1000).contains(x)))
                })
            {
                let prob = 1.0 - 0.5f64.powi(n as i32);
                return Some(format!(
                    "P(at least one head) = 1 \u{2212} (1/2)^{} = {}.",
                    n,
                    fmt_num(prob)
                ));
            }
            return None;
        }
        // At least one six in n rolls.
        if has(toks, "least") && (has(toks, "six") || has(toks, "sixes") || has(toks, "6")) {
            if let Some(n) = number_after(toks, "in")
                .and_then(as_int)
                .filter(|x| (1..=1000).contains(x))
                .or_else(|| {
                    all_numbers(toks)
                        .into_iter()
                        .find_map(|v| as_int(v).filter(|x| (1..=1000).contains(x)))
                })
            {
                let prob = 1.0 - (5.0f64 / 6.0).powi(n as i32);
                return Some(format!(
                    "P(at least one six) = 1 \u{2212} (5/6)^{} = {}.",
                    n,
                    fmt_num(prob)
                ));
            }
            return None;
        }
        // Binomial: "exactly k heads in n flips".
        if has(toks, "heads") && (has(toks, "exactly") || has(toks, "flips") || has(toks, "tosses")) {
            let k = number_after(toks, "exactly").and_then(as_int);
            let hidx = toks.iter().position(|t| t == "heads").unwrap_or(0);
            let n = next_number_from(toks, hidx + 1).and_then(|(v, _)| as_int(v));
            if let (Some(k), Some(n)) = (k, n) {
                if let Some(cstr) = choose_count(n, k) {
                    if let Ok(c) = cstr.parse::<f64>() {
                        let total = 2f64.powi(n as i32);
                        let p = c / total;
                        return Some(format!(
                            "P = C({}, {})/2^{} = {}/{} = {}.",
                            n,
                            k,
                            n,
                            fmt_num(c),
                            fmt_num(total),
                            fmt_num(p)
                        ));
                    }
                }
            }
            return None;
        }
        // Cards from a standard deck.
        if has(toks, "deck") || has(toks, "card") || has(toks, "cards") {
            // Two of the same rank: "two aces from a deck".
            if (has(toks, "aces") || has(toks, "kings") || has(toks, "queens") || has(toks, "jacks"))
                && (has(toks, "two") || has(toks, "2"))
            {
                let g = gcd_i64(6, 1326);
                return Some(format!(
                    "P = C(4, 2)/C(52, 2) = 6/1326 = {}/{} \u{2248} {}.",
                    6 / g,
                    1326 / g,
                    fmt_num(6.0 / 1326.0)
                ));
            }
            if has(toks, "king") || has(toks, "ace") || has(toks, "queen") || has(toks, "jack") {
                return Some(
                    "There are 4 of each rank in a 52-card deck: 4/52 = 1/13 \u{2248} 0.076923."
                        .to_string(),
                );
            }
            if has(toks, "red") {
                return Some(
                    "26 of the 52 cards are red: 26/52 = 1/2 = 0.5.".to_string(),
                );
            }
            if has(toks, "heart") || has(toks, "hearts") || has(toks, "diamond")
                || has(toks, "club") || has(toks, "spade")
            {
                return Some(
                    "13 of the 52 cards are that suit: 13/52 = 1/4 = 0.25.".to_string(),
                );
            }
            return None;
        }
        // Expected value / variance of a fair die.
        if (has(toks, "die") || has(toks, "dice")) && has(toks, "expected") {
            let two = has(toks, "two") || has(toks, "2");
            let ev = if two { 7.0 } else { 3.5 };
            return Some(format!(
                "The expected value is {} (the average of 1..6{}).",
                fmt_num(ev),
                if two { ", summed over two dice" } else { "" }
            ));
        }
        if (has(toks, "die") || has(toks, "dice")) && has(toks, "variance") {
            let v = if has(toks, "two") { 35.0 / 6.0 } else { 35.0 / 12.0 };
            return Some(format!(
                "The variance is {} (35/12{}).",
                fmt_num(v),
                if has(toks, "two") { " for one die; double for two" } else { "" }
            ));
        }
        if has(toks, "heads") {
            let k = number_after(toks, "of")
                .filter(|_| has(toks, "two") || has(toks, "three"))
                .and_then(|_| {
                    all_numbers(toks)
                        .into_iter()
                        .find(|v| as_int(*v).map(|x| (1..=20).contains(&x)).unwrap_or(false))
                })
                .unwrap_or(1.0);
            let p = 0.5f64.powf(k);
            return Some(format!(
                "The probability is {} ({}).",
                fmt_num(p),
                if k == 1.0 { "1/2".to_string() } else { format!("(1/2)^{}", fmt_num(k)) }
            ));
        }
        if has(toks, "rolling") || has(toks, "roll") {
            if let Some(faces) = number_after(toks, "rolling").or_else(|| number_after(toks, "roll")) {
                if let Some(f) = as_int(faces).filter(|x| *x >= 2) {
                    return Some(format!(
                        "The probability is 1/{} ({}).",
                        f,
                        fmt_num(1.0 / f as f64)
                    ));
                }
            }
        }
    }

    if has(toks, "choose") || has(toks, "combination") || has(toks, "combinations") {
        let kw = if has(toks, "choose") { "choose" } else { "combination" };
        let kw = if toks.iter().any(|t| t == kw) { kw } else { "combinations" };
        if let Some((k, n)) = from_pattern(toks, kw) {
            if let Some(c) = choose_count(n, k) {
                return Some(format!("C({}, {}) = {}.", n, k, c));
            }
        }
        return None;
    }

    if has(toks, "permute") || has(toks, "permutation") || has(toks, "permutations")
        || has(toks, "arrange") || has(toks, "arrangements")
    {
        let kw = ["permutations", "permutation", "permute", "arrangements", "arrange"]
            .iter()
            .find(|k| has(toks, k))
            .copied()?;
        // "permutations of 5" → k = n.
        if kw.starts_with("permutation") && !has(toks, "from") {
            if let Some(n) = number_after(toks, "of").and_then(as_int) {
                if let Some(p) = permute_count(n, n) {
                    return Some(format!("{}! = {}.", n, p));
                }
            }
        }
        if let Some((k, n)) = from_pattern(toks, kw) {
            if let Some(p) = permute_count(n, k) {
                return Some(format!("P({}, {}) = {}.", n, k, p));
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Geometry formulas with values
// ---------------------------------------------------------------------------

/// Numbers appearing in raw text (for "(1, 2)" points / "[[2,3],[1,4]]").
fn raw_numbers(raw: &str) -> Vec<f64> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let neg = c == '-'
            && i + 1 < chars.len()
            && (chars[i + 1].is_ascii_digit() || chars[i + 1] == '.')
            && (i == 0 || matches!(chars[i - 1], '(' | ',' | ' ' | '+' | '['));
        let start_digit = c.is_ascii_digit()
            || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit());
        if start_digit || neg {
            let mut text = String::new();
            let mut j = i;
            if neg {
                text.push('-');
                j += 1;
            }
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
                text.push(chars[j]);
                j += 1;
            }
            if let Ok(v) = text.parse::<f64>() {
                out.push(v);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn paren_groups(raw: &str) -> Vec<Vec<f64>> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '(' {
            let mut j = i + 1;
            let mut inner = String::new();
            while j < chars.len() && chars[j] != ')' {
                inner.push(chars[j]);
                j += 1;
            }
            if j < chars.len() {
                let nums = raw_numbers(&inner);
                if !nums.is_empty() {
                    out.push(nums);
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Analytic geometry & small linear algebra from raw text:
/// distance/midpoint/slope between points, dot product,
/// 2x2 determinant, complex magnitude.
fn point_math_answer(toks: &[String], raw: &str) -> Option<String> {
    // Determinant of [[a, b], [c, d]] = ad - bc.
    if has(toks, "determinant") && raw.contains("[[") {
        let nums = raw_numbers(raw);
        if nums.len() == 4 {
            let det = nums[0] * nums[3] - nums[1] * nums[2];
            return Some(format!(
                "det = {} \u{00d7} {} \u{2212} {} \u{00d7} {} = {}.",
                fmt_num(nums[0]),
                fmt_num(nums[3]),
                fmt_num(nums[1]),
                fmt_num(nums[2]),
                fmt_num(det)
            ));
        }
        return None;
    }

    // Complex arithmetic: "sum of the complex numbers 3+2i and 1+4i",
    // "product of the complex numbers (1+2i) and (3+4i)".
    if has(toks, "sum") || has(toks, "product") || has(toks, "add") || has(toks, "multiply") {
        let mut complexes: Vec<(f64, f64, String)> = Vec::new();
        for cand in raw.split_whitespace() {
            let cand =
                cand.trim_matches(|c: char| !c.is_alphanumeric() && c != '+' && c != '-');
            if !cand.ends_with('i') || cand.len() < 3 {
                continue;
            }
            let body = &cand[..cand.len() - 1];
            if let Some(idx) = body.rfind(['+', '-']) {
                if idx > 0 {
                    if let (Ok(re), Ok(im)) =
                        (body[..idx].parse::<f64>(), body[idx..].parse::<f64>())
                    {
                        complexes.push((re, im, cand.to_string()));
                    }
                }
            }
        }
        if complexes.len() >= 2 {
            let fmt_c = |re: f64, im: f64| -> String {
                if im < 0.0 {
                    format!("{} - {}i", fmt_num(re), fmt_num(-im))
                } else if im == 0.0 {
                    fmt_num(re)
                } else {
                    format!("{} + {}i", fmt_num(re), fmt_num(im))
                }
            };
            let (r1, i1, s1) = complexes[0].clone();
            let (r2, i2, s2) = complexes[1].clone();
            if has(toks, "product") || has(toks, "multiply") {
                let (re, im) = (r1 * r2 - i1 * i2, r1 * i2 + i1 * r2);
                return Some(format!("{} \u{00d7} {} = {}.", s1, s2, fmt_c(re, im)));
            }
            return Some(format!("{} + {} = {}.", s1, s2, fmt_c(r1 + r2, i1 + i2)));
        }
    }

    // Complex magnitude |a+bi|.
    if has(toks, "complex") || has(toks, "magnitude") {
        for cand in raw.split_whitespace() {
            let cand = cand.trim_matches(|c: char| !c.is_alphanumeric() && c != '+' && c != '-');
            if !cand.ends_with('i') || cand.len() < 3 {
                continue;
            }
            let body = &cand[..cand.len() - 1];
            let (re, im) = match body.rfind(['+', '-']) {
                Some(idx) if idx > 0 => {
                    let re: f64 = body[..idx].parse().ok()?;
                    let im_str = &body[idx..];
                    let im: f64 = im_str.parse().ok()?;
                    (re, im)
                }
                _ => continue,
            };
            let mag = (re * re + im * im).sqrt();
            let disp = cand.trim_start_matches('|').trim_end_matches('|');
            return Some(format!(
                "|{}| = \u{221a}({}^2 + {}^2) = {}.",
                disp,
                fmt_num(re),
                fmt_num(im),
                fmt_num(mag)
            ));
        }
    }

    // Vector magnitude from a single point: |(3, 4)| = 5.
    if (has(toks, "vector") || has(toks, "vectors")) && has(toks, "magnitude") {
        let groups1 = paren_groups(raw);
        if groups1.len() == 1 && groups1[0].len() >= 2 {
            let mag: f64 = groups1[0].iter().map(|v| v * v).sum::<f64>().sqrt();
            let show = groups1[0]
                .iter()
                .map(|v| fmt_num(*v))
                .collect::<Vec<_>>()
                .join(", ");
            let squares = groups1[0]
                .iter()
                .map(|v| format!("{}^2", fmt_num(*v)))
                .collect::<Vec<_>>()
                .join(" + ");
            return Some(format!(
                "magnitude of ({}) = \u{221a}({}) = {}.",
                show,
                squares,
                fmt_num(mag)
            ));
        }
    }

    let groups = paren_groups(raw);
    if groups.len() < 2 {
        return None;
    }
    let (p, q) = (&groups[0], &groups[1]);
    if p.len() != q.len() || p.is_empty() {
        return None;
    }

    if has(toks, "angle") && (has(toks, "vector") || has(toks, "vectors")) {
        let dot_a: f64 = p.iter().zip(q.iter()).map(|(a, b)| a * b).sum();
        let na: f64 = p.iter().map(|v| v * v).sum::<f64>().sqrt();
        let nb: f64 = q.iter().map(|v| v * v).sum::<f64>().sqrt();
        if na > 0.0 && nb > 0.0 {
            let cos = (dot_a / (na * nb)).clamp(-1.0, 1.0);
            let deg = cos.acos() * 180.0 / std::f64::consts::PI;
            return Some(format!(
                "angle = acos({} / ({} \u{00d7} {})) = {} degrees.",
                fmt_num(dot_a),
                fmt_num(na),
                fmt_num(nb),
                fmt_num(deg)
            ));
        }
        return None;
    }
    if has(toks, "dot") {
        let dot: f64 = p.iter().zip(q.iter()).map(|(a, b)| a * b).sum();
        let show = |g: &[f64]| {
            g.iter().map(|v| fmt_num(*v)).collect::<Vec<_>>().join(", ")
        };
        return Some(format!(
            "({}) \u{00b7} ({}) = {} ({}).",
            show(p),
            show(q),
            fmt_num(dot),
            p.iter().zip(q.iter()).map(|(a, b)| format!("{} \u{00d7} {}", fmt_num(*a), fmt_num(*b))).collect::<Vec<_>>().join(" + ")
        ));
    }
    if has(toks, "midpoint") && p.len() == 2 {
        let mx = (p[0] + q[0]) / 2.0;
        let my = (p[1] + q[1]) / 2.0;
        return Some(format!(
            "Midpoint = (({} + {})/2, ({} + {})/2) = ({}, {}).",
            fmt_num(p[0]),
            fmt_num(q[0]),
            fmt_num(p[1]),
            fmt_num(q[1]),
            fmt_num(mx),
            fmt_num(my)
        ));
    }
    if has(toks, "slope") && p.len() == 2 {
        let dx = q[0] - p[0];
        if dx == 0.0 {
            return Some("The slope is undefined (vertical line).".to_string());
        }
        let slope = (q[1] - p[1]) / dx;
        return Some(format!(
            "Slope = ({} \u{2212} {}) / ({} \u{2212} {}) = {}.",
            fmt_num(q[1]),
            fmt_num(p[1]),
            fmt_num(q[0]),
            fmt_num(p[0]),
            fmt_num(slope)
        ));
    }
    if has(toks, "distance") {
        let d2: f64 = p.iter().zip(q.iter()).map(|(a, b)| (a - b) * (a - b)).sum();
        let d = d2.sqrt();
        return Some(format!(
            "Distance = \u{221a}({}) = {}.",
            p.iter().zip(q.iter()).map(|(a, b)| format!("({} \u{2212} {})^2", fmt_num(*a), fmt_num(*b))).collect::<Vec<_>>().join(" + "),
            fmt_num(d)
        ));
    }
    None
}

fn geometry_answer(toks: &[String], raw: &str) -> Option<String> {
    if let Some(a) = point_math_answer(toks, raw) {
        return Some(a);
    }
    // Pressure = force / area. Lives here (top of geometry) so the
    // square-area branch below cannot hijack "square meters" phrasing.
    if has(toks, "pressure") && has(toks, "force") {
        let f = number_after(toks, "force");
        let a = number_after(toks, "area");
        if let (Some(f), Some(a)) = (f, a) {
            if a > 0.0 {
                return Some(format!(
                    "pressure = {} / {} = {} Pa.",
                    fmt_num(f),
                    fmt_num(a),
                    fmt_num(f / a)
                ));
            }
        }
        return None;
    }

    let radius = number_after(toks, "radius").or_else(|| {
        number_after(toks, "diameter").map(|d| d / 2.0)
    });

    if has(toks, "circle") && radius.is_some() {
        let r = radius.unwrap();
        if has(toks, "circumference") {
            return Some(format!(
                "Circumference = 2πr = 2 × π × {} ≈ {}.",
                fmt_num(r),
                fmt_num(2.0 * PI * r)
            ));
        }
        if has(toks, "area") {
            return Some(format!(
                "Area = πr² = π × {}² ≈ {}.",
                fmt_num(r),
                fmt_num(PI * r * r)
            ));
        }
    }

    if has(toks, "sphere") && has(toks, "volume") {
        if let Some(r) = radius {
            return Some(format!(
                "Volume = (4/3)πr³ = (4/3) × π × {}³ ≈ {}.",
                fmt_num(r),
                fmt_num(4.0 / 3.0 * PI * r.powi(3))
            ));
        }
    }

    if has(toks, "cylinder") && has(toks, "volume") {
        if let (Some(r), Some(h)) = (radius, number_after(toks, "height")) {
            return Some(format!(
                "Volume = πr²h = π × {}² × {} ≈ {}.",
                fmt_num(r),
                fmt_num(h),
                fmt_num(PI * r * r * h)
            ));
        }
    }

    if has(toks, "sector") && has(toks, "area") {
        let ang = number_after(toks, "angle").or_else(|| {
            numbers_before_unit(toks, &["degrees", "degree"])
                .into_iter()
                .next()
        });
        if let (Some(r), Some(a)) = (radius, ang) {
            return Some(format!(
                "Sector area = ({}°/360°) \u{00d7} \u{03c0} \u{00d7} {}^2 \u{2248} {}.",
                fmt_num(a),
                fmt_num(r),
                fmt_num(a / 360.0 * PI * r * r)
            ));
        }
    }

    if has(toks, "arc") && has(toks, "length") {
        let ang = number_after(toks, "angle").or_else(|| {
            numbers_before_unit(toks, &["degrees", "degree"])
                .into_iter()
                .next()
        });
        if let (Some(r), Some(a)) = (radius, ang) {
            return Some(format!(
                "Arc length = ({}°/360°) \u{00d7} 2 \u{00d7} \u{03c0} \u{00d7} {} \u{2248} {}.",
                fmt_num(a),
                fmt_num(r),
                fmt_num(a / 360.0 * 2.0 * PI * r)
            ));
        }
    }

    if has(toks, "cube") && has(toks, "surface") {
        if let Some(sd) = number_after(toks, "side")
            .or_else(|| all_numbers(toks).into_iter().next())
        {
            return Some(format!(
                "Surface area = 6s\u{00b2} = 6 \u{00d7} {}^2 = {}.",
                fmt_num(sd),
                fmt_num(6.0 * sd * sd)
            ));
        }
    }

    if has(toks, "cone") && has(toks, "volume") {
        if let (Some(r), Some(h)) = (radius, number_after(toks, "height")) {
            return Some(format!(
                "Volume = (1/3)\u{03c0}r\u{00b2}h = (1/3) \u{00d7} \u{03c0} \u{00d7} {}^2 \u{00d7} {} \u{2248} {}.",
                fmt_num(r),
                fmt_num(h),
                fmt_num(PI * r * r * h / 3.0)
            ));
        }
    }

    if has(toks, "sphere") && has(toks, "surface") {
        if let Some(r) = radius {
            return Some(format!(
                "Surface area = 4\u{03c0}r\u{00b2} = 4 \u{00d7} \u{03c0} \u{00d7} {}^2 \u{2248} {}.",
                fmt_num(r),
                fmt_num(4.0 * PI * r * r)
            ));
        }
    }

    if has(toks, "cube") && has(toks, "volume") {
        let s = number_after(toks, "side").or_else(|| all_numbers(toks).into_iter().next())?;
        return Some(format!(
            "Volume = s³ = {}³ = {}.",
            fmt_num(s),
            fmt_num(s.powi(3))
        ));
    }

    if (has(toks, "cuboid") || has(toks, "box")) && has(toks, "volume") {
        if let (Some(l), Some(w), Some(h)) = (
            number_after(toks, "length"),
            number_after(toks, "width"),
            number_after(toks, "height"),
        ) {
            return Some(format!(
                "Volume = l × w × h = {} × {} × {} = {}.",
                fmt_num(l),
                fmt_num(w),
                fmt_num(h),
                fmt_num(l * w * h)
            ));
        }
    }

    if has(toks, "triangle") && has(toks, "area") {
        if let (Some(b), Some(h)) = (number_after(toks, "base"), number_after(toks, "height")) {
            return Some(format!(
                "Area = (base × height) / 2 = {} × {} / 2 = {}.",
                fmt_num(b),
                fmt_num(h),
                fmt_num(b * h / 2.0)
            ));
        }
    }

    if has(toks, "trapezoid") && has(toks, "area") {
        let ns = all_numbers(toks);
        if ns.len() >= 2 {
            if let Some(h) = number_after(toks, "height") {
                let area = (ns[0] + ns[1]) / 2.0 * h;
                return Some(format!(
                    "Area = ({} + {})/2 \u{00d7} {} = {}.",
                    fmt_num(ns[0]),
                    fmt_num(ns[1]),
                    fmt_num(h),
                    fmt_num(area)
                ));
            }
        }
    }

    if has(toks, "rectangle") {
        let l = number_after(toks, "length");
        let w = number_after(toks, "width");
        if let (Some(l), Some(w)) = (l, w) {
            if has(toks, "perimeter") {
                return Some(format!(
                    "Perimeter = 2 × ({} + {}) = {}.",
                    fmt_num(l),
                    fmt_num(w),
                    fmt_num(2.0 * (l + w))
                ));
            }
            if has(toks, "area") {
                return Some(format!(
                    "Area = {} × {} = {}.",
                    fmt_num(l),
                    fmt_num(w),
                    fmt_num(l * w)
                ));
            }
        }
    }

    if has(toks, "square") {
        if let Some(s) = number_after(toks, "side").or_else(|| {
            if has(toks, "side") { None } else { all_numbers(toks).into_iter().next() }
        }) {
            if has(toks, "perimeter") {
                return Some(format!(
                    "Perimeter = 4 × {} = {}.",
                    fmt_num(s),
                    fmt_num(4.0 * s)
                ));
            }
            if has(toks, "area") {
                return Some(format!("Area = {}² = {}.", fmt_num(s), fmt_num(s * s)));
            }
        }
    }

    // Diagonal of a square: s*sqrt(2).
    if has(toks, "square") && has(toks, "diagonal") {
        if let Some(sd) = number_after(toks, "side")
            .or_else(|| all_numbers(toks).into_iter().next())
        {
            return Some(format!(
                "Diagonal = {} \u{00d7} \u{221a}2 = {}.",
                fmt_num(sd),
                fmt_num(sd * std::f64::consts::SQRT_2)
            ));
        }
    }

    // Height of an equilateral triangle: s*sqrt(3)/2.
    if has(toks, "equilateral") && has(toks, "height") {
        if let Some(sd) = number_after(toks, "side")
            .or_else(|| all_numbers(toks).into_iter().next())
        {
            return Some(format!(
                "Height = {} \u{00d7} \u{221a}3/2 = {}.",
                fmt_num(sd),
                fmt_num(sd * 3.0f64.sqrt() / 2.0)
            ));
        }
    }

    // Regular polygon interior/exterior angles and diagonal count.
    {
        let sides: Option<i64> = [
            ("triangle", 3i64),
            ("quadrilateral", 4),
            ("pentagon", 5),
            ("hexagon", 6),
            ("heptagon", 7),
            ("octagon", 8),
            ("nonagon", 9),
            ("decagon", 10),
            ("dodecagon", 12),
        ]
        .iter()
        .find(|(name, _)| has(toks, name))
        .map(|&(_, n)| n);
        if let Some(n) = sides {
            if has(toks, "interior") {
                let ang = (n as f64 - 2.0) * 180.0 / n as f64;
                return Some(format!(
                    "Each interior angle of a regular {}-gon = {} degrees.",
                    n,
                    fmt_num(ang)
                ));
            }
            if has(toks, "exterior") {
                let ang = 360.0 / n as f64;
                return Some(format!(
                    "Each exterior angle of a regular {}-gon = {} degrees.",
                    n,
                    fmt_num(ang)
                ));
            }
            if has(toks, "diagonals") {
                let d = n * (n - 3) / 2;
                return Some(format!(
                    "A {}-gon has number of diagonals = {}.",
                    n, d
                ));
            }
        }
    }

    // Triangle inequality: "can a triangle have sides 2, 3, 9"?
    if has(toks, "triangle")
        && has(toks, "sides")
        && !has(toks, "angle")
        && !has(toks, "cosines")
    {
        let ns = all_numbers(toks);
        if ns.len() >= 3 {
            let mut sorted = [ns[0], ns[1], ns[2]];
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let (s0, s1, s2) = (sorted[0], sorted[1], sorted[2]);
            if s0 + s1 > s2 {
                return Some(format!(
                    "Yes \u{2014} {}, {} and {} satisfy the triangle inequality (each pair sums to more than the third side).",
                    fmt_num(s0),
                    fmt_num(s1),
                    fmt_num(s2)
                ));
            }
            return Some(format!(
                "No \u{2014} sides {}, {} and {} fail the triangle inequality (the two shorter sides sum to {}, not more than {}).",
                fmt_num(s0),
                fmt_num(s1),
                fmt_num(s2),
                fmt_num(s0 + s1),
                fmt_num(s2)
            ));
        }
    }

    // Law of cosines: third side from two sides + included angle.
    if has(toks, "cosines") {
        let ns = all_numbers(toks);
        if ns.len() >= 3 {
            let (a, b, ang) = (ns[0], ns[1], ns[2]);
            let rad = ang * PI / 180.0;
            let c = (a * a + b * b - 2.0 * a * b * rad.cos()).sqrt();
            return Some(format!(
                "By the law of cosines: c\u{00b2} = {}^2 + {}^2 \u{2212} 2\u{00d7}{}\u{00d7}{}\u{00d7}cos({}) = {}, so c = {}.",
                fmt_num(a),
                fmt_num(b),
                fmt_num(a),
                fmt_num(b),
                fmt_num(ang),
                fmt_num(a * a + b * b - 2.0 * a * b * rad.cos()),
                fmt_num(c)
            ));
        }
        return None;
    }

    if has(toks, "hypotenuse") {
        let ns = all_numbers(toks);
        if ns.len() >= 2 {
            let h = (ns[0] * ns[0] + ns[1] * ns[1]).sqrt();
            return Some(format!(
                "By Pythagoras: {}² + {}² = {} + {} = {}, so the hypotenuse is √{} = {}.",
                fmt_num(ns[0]),
                fmt_num(ns[1]),
                fmt_num(ns[0] * ns[0]),
                fmt_num(ns[1] * ns[1]),
                fmt_num(ns[0] * ns[0] + ns[1] * ns[1]),
                fmt_num(ns[0] * ns[0] + ns[1] * ns[1]),
                fmt_num(h)
            ));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Finance: interest, discount, percent change, ratio shares
// ---------------------------------------------------------------------------

/// The percentage value in the question: number before "%"/"percent".
fn percent_value(toks: &[String]) -> Option<(f64, usize)> {
    // token like "20%"
    for (i, t) in toks.iter().enumerate() {
        if t.ends_with('%') {
            if let Some(v) = parse_digit_token(t) {
                return Some((v, i));
            }
        }
        if t == "percent" {
            // number right before "percent"
            let mut j = i;
            while j > 0 {
                j -= 1;
                if let Some((v, end)) = parse_number_at(toks, j) {
                    if end == i {
                        return Some((v, j));
                    }
                    break;
                }
            }
        }
    }
    None
}

fn finance_answer(toks: &[String]) -> Option<String> {
    // Tax amount: "how much tax is 8% on 250 dollars".
    if has(toks, "tax") {
        if let Some((pct, pidx)) = percent_value(toks) {
            let amount = {
                let mut found = None;
                let mut i = 0;
                while i < toks.len() && found.is_none() {
                    match parse_number_at(toks, i) {
                        Some((v, next)) => {
                            if i != pidx {
                                found = Some(v);
                            }
                            i = next;
                        }
                        None => i += 1,
                    }
                }
                found
            };
            if let Some(a) = amount {
                return Some(format!(
                    "tax = {}% of {} = {}.",
                    fmt_num(pct),
                    fmt_num(a),
                    fmt_num(a * pct / 100.0)
                ));
            }
        }
    }

    // Percent increase/decrease: "from 80 to 100 ... percent increase"
    if (has(toks, "increase") || has(toks, "decrease") || has(toks, "change"))
        && (has(toks, "percent") || toks.iter().any(|t| t.ends_with('%')))
    {
        if let Some(from) = number_after(toks, "from") {
            // next number after "to" following "from"
            let from_idx = toks.iter().position(|t| t == "from").unwrap_or(0);
            let to_val = toks[from_idx..]
                .iter()
                .position(|t| t == "to")
                .and_then(|rel| next_number_from(toks, from_idx + rel + 1))
                .map(|(v, _)| v);
            if let Some(to) = to_val {
                if from != 0.0 {
                    let pct = (to - from) / from.abs() * 100.0;
                    let kind = if pct > 0.0 {
                        "increase"
                    } else if pct < 0.0 {
                        "decrease"
                    } else {
                        "change"
                    };
                    return Some(format!(
                        "That is a {} of {}% (from {} to {}).",
                        kind,
                        fmt_num(pct.abs()),
                        fmt_num(from),
                        fmt_num(to)
                    ));
                }
            }
        }
    }

    // Discount: "20% off 150"
    if has(toks, "off") {
        if let Some((pct, pidx)) = percent_value(toks) {
            let base = {
                let mut found = None;
                let mut i = 0;
                while i < toks.len() && found.is_none() {
                    match parse_number_at(toks, i) {
                        Some((v, next)) => {
                            if i != pidx {
                                found = Some(v);
                            }
                            i = next;
                        }
                        None => i += 1,
                    }
                }
                found
            };
            if let Some(price) = base {
                let after = price * (1.0 - pct / 100.0);
                return Some(format!(
                    "{}% off {} gives {} (you save {}).",
                    fmt_num(pct),
                    fmt_num(price),
                    fmt_num(after),
                    fmt_num(price - after)
                ));
            }
        }
    }

    // Future value with compounding frequency.
    if has(toks, "future") && has(toks, "value") {
        if let Some((rate, pidx)) = percent_value(toks) {
            let principal = {
                let mut found = None;
                let mut i = 0;
                while i < toks.len() && found.is_none() {
                    match parse_number_at(toks, i) {
                        Some((v, next)) => {
                            if i != pidx {
                                found = Some(v);
                            }
                            i = next;
                        }
                        None => i += 1,
                    }
                }
                found
            };
            let years = {
                let mut found = None;
                let mut i = 0;
                while i + 1 < toks.len() && found.is_none() {
                    if toks[i + 1].starts_with("year") {
                        if let Some((v, e)) = parse_number_at(toks, i) {
                            if e == i + 1 {
                                found = Some(v);
                            }
                        }
                    }
                    i += 1;
                }
                found
            };
            if let (Some(p), Some(y)) = (principal, years) {
                let freq = if has(toks, "monthly") {
                    12.0
                } else if has(toks, "quarterly") {
                    4.0
                } else if has(toks, "semiannually") || has(toks, "semi-annually") {
                    2.0
                } else if has(toks, "weekly") {
                    52.0
                } else if has(toks, "daily") {
                    365.0
                } else {
                    1.0
                };
                let total = p * (1.0 + rate / 100.0 / freq).powf(freq * y);
                return Some(format!(
                    "Future value = {} \u{00d7} (1 + {}%/{})^{} = {}.",
                    fmt_num(p),
                    fmt_num(rate),
                    fmt_num(freq),
                    fmt_num(freq * y),
                    fmt_num(total)
                ));
            }
        }
        return None;
    }

    // Amortised loan payment.
    if has(toks, "loan") && has(toks, "payment") {
        if let Some((rate, _pidx)) = percent_value(toks) {
            let principal = all_numbers(toks).into_iter().find(|v| *v != rate);
            let years = {
                let mut found = None;
                let mut i = 0;
                while i + 1 < toks.len() && found.is_none() {
                    if toks[i + 1].starts_with("year") {
                        if let Some((v, e)) = parse_number_at(toks, i) {
                            if e == i + 1 {
                                found = Some(v);
                            }
                        }
                    }
                    i += 1;
                }
                found
            };
            if let (Some(p), Some(y)) = (principal, years) {
                let r = rate / 100.0 / 12.0;
                let n = y * 12.0;
                if r > 0.0 && n > 0.0 {
                    let pmt = p * r / (1.0 - (1.0 + r).powf(-n));
                    return Some(format!(
                        "Monthly payment = P\u{00b7}r/(1\u{2212}(1+r)^\u{2212}n) = {} \u{00d7} {}/(1 \u{2212} (1+{})^-{}) = {} per month.",
                        fmt_num(p),
                        fmt_num(r),
                        fmt_num(r),
                        fmt_num(n),
                        fmt_num(pmt)
                    ));
                }
            }
        }
        return None;
    }

    // Present value: amount discounted back over the years.
    if has(toks, "present") && has(toks, "value") {
        if let Some((rate, pidx)) = percent_value(toks) {
            let amount = {
                let mut found = None;
                let mut i = 0;
                while i < toks.len() && found.is_none() {
                    match parse_number_at(toks, i) {
                        Some((v, next)) => {
                            if i != pidx {
                                found = Some(v);
                            }
                            i = next;
                        }
                        None => i += 1,
                    }
                }
                found
            };
            let years = {
                let mut found = None;
                let mut i = 0;
                while i + 1 < toks.len() && found.is_none() {
                    if toks[i + 1].starts_with("year") {
                        if let Some((v, e)) = parse_number_at(toks, i) {
                            if e == i + 1 {
                                found = Some(v);
                            }
                        }
                    }
                    i += 1;
                }
                found
            };
            if let (Some(a), Some(y)) = (amount, years) {
                let pv = a / (1.0 + rate / 100.0).powf(y);
                return Some(format!(
                    "Present value = {} / (1 + {}%)^{} = {} (discounted {} years at {}%).",
                    fmt_num(a),
                    fmt_num(rate),
                    fmt_num(y),
                    fmt_num(pv),
                    fmt_num(y),
                    fmt_num(rate)
                ));
            }
        }
        return None;
    }

    // Rule of 72: doubling time.
    if has(toks, "double") {
        if let Some((rate, _)) = percent_value(toks) {
            if rate > 0.0 {
                return Some(format!(
                    "By the rule of 72: doubling time \u{2248} 72/{} = {} years.",
                    fmt_num(rate),
                    fmt_num(72.0 / rate)
                ));
            }
        }
    }

    // Straight-line depreciation per year.
    if has(toks, "depreciation") {
        let amount = all_numbers(toks).into_iter().next();
        let years = {
            let mut found = None;
            let mut i = 0;
            while i + 1 < toks.len() && found.is_none() {
                if toks[i + 1].starts_with("year") {
                    if let Some((v, e)) = parse_number_at(toks, i) {
                        if e == i + 1 {
                            found = Some(v);
                        }
                    }
                }
                i += 1;
            }
            found
        };
        if let (Some(a), Some(y)) = (amount, years) {
            if y > 0.0 {
                return Some(format!(
                    "Straight-line depreciation = {} / {} = {} per year.",
                    fmt_num(a),
                    fmt_num(y),
                    fmt_num(a / y)
                ));
            }
        }
        return None;
    }

    // Interest: simple & compound.
    if has(toks, "interest") {
        if let Some((rate, _)) = percent_value(toks) {
            let years = {
                // "<n> years" pattern anywhere.
                let mut found = None;
                let mut i = 0;
                while i + 1 < toks.len() && found.is_none() {
                    if toks[i + 1].starts_with("year") {
                        if let Some((v, e)) = parse_number_at(toks, i) {
                            if e == i + 1 {
                                found = Some(v);
                            }
                        }
                    }
                    i += 1;
                }
                found
            };
            let principal = all_numbers(toks)
                .into_iter()
                .find(|v| *v != rate);
            if let (Some(p), Some(y)) = (principal, years) {
                if has(toks, "compound") {
                    let total = p * (1.0 + rate / 100.0).powf(y);
                    return Some(format!(
                        "{} at {}% compounded for {} years grows to {} (interest earned: {}).",
                        fmt_num(p),
                        fmt_num(rate),
                        fmt_num(y),
                        fmt_num(total),
                        fmt_num(total - p)
                    ));
                }
                let interest = p * rate / 100.0 * y;
                return Some(format!(
                    "Simple interest on {} at {}% for {} years is {} (total {}).",
                    fmt_num(p),
                    fmt_num(rate),
                    fmt_num(y),
                    fmt_num(interest),
                    fmt_num(p + interest)
                ));
            }
        }
    }

    // Ratio sharing: "divide 100 in the ratio 2:3" (any number of parts).
    if has(toks, "ratio") && (has(toks, "divide") || has(toks, "split") || has(toks, "share")) {
        let ratio_tok = toks.iter().find(|t| t.contains(':') && !t.ends_with(':'));
        if let Some(rt) = ratio_tok {
            let parts: Vec<&str> = rt.split(':').collect();
            let parsed: Vec<f64> =
                parts.iter().filter_map(|p| p.parse::<f64>().ok()).collect();
            if parsed.len() == parts.len() && parsed.len() >= 2 {
                let total = all_numbers(toks).into_iter().next();
                if let Some(total) = total {
                    let sum: f64 = parsed.iter().sum();
                    if sum != 0.0 {
                        let shares: Vec<String> = parsed
                            .iter()
                            .map(|pp| fmt_num(total * pp / sum))
                            .collect();
                        if parsed.len() == 2 {
                            return Some(format!(
                                "In the ratio {}:{}, {} splits into {} and {} ({} + {} = {}, {} parts in total).",
                                fmt_num(parsed[0]),
                                fmt_num(parsed[1]),
                                fmt_num(total),
                                shares[0],
                                shares[1],
                                shares[0],
                                shares[1],
                                fmt_num(total),
                                fmt_num(sum)
                            ));
                        }
                        return Some(format!(
                            "In the ratio {}, {} splits into {} ({} parts in total).",
                            parts.join(":"),
                            fmt_num(total),
                            shares.join(", "),
                            fmt_num(sum)
                        ));
                    }
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Algebra templates: sum/difference, sum/product, ages, motion, work
// ---------------------------------------------------------------------------

/// Parse one polynomial term token like "x^2", "3x^2", "5x", "7".
/// Returns (coefficient, power).
fn parse_poly_term(body: &str) -> Option<(f64, usize)> {
    if let Some(xpos) = body.find('x') {
        let coef_s = &body[..xpos];
        let coef: f64 = if coef_s.is_empty() {
            1.0
        } else {
            coef_s.parse().ok()?
        };
        let rest = &body[xpos + 1..];
        let power: usize = if rest.is_empty() {
            1
        } else if let Some(e) = rest.strip_prefix('^') {
            e.parse().ok()?
        } else {
            return None;
        };
        if power > 12 {
            return None;
        }
        Some((coef, power))
    } else {
        Some((body.parse::<f64>().ok()?, 0))
    }
}

/// Parse a sum of simple polynomial terms (in `x`) into coefficients
/// indexed by power: result[p] is the coefficient of x^p. Tokens are
/// whitespace-separated terms with optional standalone "-" separators
/// ("+" tokens never survive the tokenizer, which is fine: additions
/// are the default). Returns `None` on any token that is not a term.
fn parse_poly(toks: &[String]) -> Option<Vec<f64>> {
    let mut coeffs: Vec<f64> = Vec::new();
    let mut pending_sign = 1.0f64;
    let mut any = false;
    for t in toks {
        if t == "-" {
            pending_sign = -1.0;
            continue;
        }
        if t == "+" {
            pending_sign = 1.0;
            continue;
        }
        let (sgn, body) = match t.strip_prefix('-') {
            Some(r) => (-pending_sign, r),
            None => (pending_sign, t.as_str()),
        };
        pending_sign = 1.0;
        let (coef, power) = parse_poly_term(body)?;
        if coeffs.len() <= power {
            coeffs.resize(power + 1, 0.0);
        }
        coeffs[power] += sgn * coef;
        any = true;
    }
    if any {
        Some(coeffs)
    } else {
        None
    }
}

fn algebra_answer(toks: &[String], raw: &str) -> Option<String> {
    // Linear equation: "solve 2x + 4 = 10 for x" (raw text supplies
    // the "=" the tokenizer drops). Degree > 1 falls through to the
    // quadratic handler below / the symbolic solver.
    if has(toks, "solve") {
        if let Some((lhs_raw, rhs_raw)) = raw.split_once('=') {
            let mut lhs_toks = tokens(&lhs_raw.to_lowercase());
            if lhs_toks.first().map(|t| t.as_str()) == Some("solve") {
                lhs_toks.remove(0);
            }
            let mut rhs_toks = tokens(&rhs_raw.to_lowercase());
            if let Some(rel) = rhs_toks.iter().position(|t| t == "for") {
                rhs_toks.truncate(rel);
            }
            if let (Some(lhs), Some(rhs)) = (parse_poly(&lhs_toks), parse_poly(&rhs_toks)) {
                let get = |cs: &[f64], p: usize| cs.get(p).copied().unwrap_or(0.0);
                let deg = |cs: &[f64]| -> usize {
                    cs.iter().rposition(|c| *c != 0.0).unwrap_or(0)
                };
                let a = get(&lhs, 1) - get(&rhs, 1);
                let b = get(&lhs, 0) - get(&rhs, 0);
                let higher =
                    (2..lhs.len().max(rhs.len())).any(|pp| get(&lhs, pp) != get(&rhs, pp));
                if !higher && a != 0.0 && deg(&lhs) <= 1 && deg(&rhs) <= 1 {
                    let x = -b / a;
                    return Some(format!("x = {}.", fmt_num(x)));
                }
            }
        }
    }

    // Quadratic equation with = 0 RHS: "solve x^2 - 5x + 6 = 0".
    if has(toks, "solve") && toks.iter().any(|t| t.contains("^2")) {
        let start = toks.iter().position(|t| t == "solve").unwrap_or(0) + 1;
        let end = toks[start..]
            .iter()
            .position(|t| t == "for")
            .map(|r| start + r)
            .unwrap_or(toks.len());
        // Only trust the parse when the RHS really is 0: the "=" token
        // is dropped by the tokenizer, so a trailing "0" token right
        // before "for"/end is our evidence. Other RHS values are left
        // to the symbolic solver downstream.
        let rhs_is_zero =
            end > start && parse_digit_token(&toks[end - 1]) == Some(0.0);
        if rhs_is_zero {
            if let Some(coeffs) = parse_poly(&toks[start..end]) {
                let a = coeffs.get(2).copied().unwrap_or(0.0);
                let b = coeffs.get(1).copied().unwrap_or(0.0);
                let c = coeffs.get(0).copied().unwrap_or(0.0);
                if a != 0.0 {
                    let disc = b * b - 4.0 * a * c;
                    if disc >= 0.0 {
                        let sq = disc.sqrt();
                        let r1 = (-b - sq) / (2.0 * a);
                        let r2 = (-b + sq) / (2.0 * a);
                        if disc == 0.0 {
                            return Some(format!("x = {} (a double root).", fmt_num(r1)));
                        }
                        let (lo, hi) = if r1 <= r2 { (r1, r2) } else { (r2, r1) };
                        return Some(format!(
                            "The roots are {} and {} (x = {} or x = {}).",
                            fmt_num(lo),
                            fmt_num(hi),
                            fmt_num(lo),
                            fmt_num(hi)
                        ));
                    }
                }
            }
        }
    }

    // Derivative at a point: "derivative of 3x^2 + 2x - 5 at x = 4".
    if has(toks, "derivative") && has(toks, "at") {
        let of_idx = toks.iter().position(|t| t == "of");
        let at_idx = toks.iter().position(|t| t == "at");
        if let (Some(of_i), Some(at_i)) = (of_idx, at_idx) {
            if at_i > of_i + 1 {
                if let Some(coeffs) = parse_poly(&toks[of_i + 1..at_i]) {
                    if let Some(x) = next_number_from(toks, at_i + 1).map(|(v, _)| v) {
                        let deriv: f64 = coeffs
                            .iter()
                            .enumerate()
                            .skip(1)
                            .map(|(p, c)| c * p as f64 * x.powi(p as i32 - 1))
                            .sum();
                        return Some(format!(
                            "f'({}) = {} (the derivative of the polynomial at x = {}).",
                            fmt_num(x),
                            fmt_num(deriv),
                            fmt_num(x)
                        ));
                    }
                }
            }
        }
    }

    // Definite integral of a polynomial: "integral of x^2 from 0 to 3".
    if has(toks, "integral") && has(toks, "from") {
        let int_i = toks.iter().position(|t| t == "integral").unwrap_or(0);
        if let Some(fi) = toks.iter().position(|t| t == "from") {
            if fi > int_i + 1 {
                let mut start = int_i + 1;
                if toks[start] == "of" {
                    start += 1;
                }
                if let Some(coeffs) = parse_poly(&toks[start..fi]) {
                    let a = number_after(toks, "from");
                    let b = toks[fi..]
                        .iter()
                        .position(|t| t == "to")
                        .and_then(|r| next_number_from(toks, fi + r + 1))
                        .map(|(v, _)| v);
                    if let (Some(a), Some(b)) = (a, b) {
                        let anti = |x: f64| -> f64 {
                            coeffs
                                .iter()
                                .enumerate()
                                .map(|(p, c)| c / (p as f64 + 1.0) * x.powi(p as i32 + 1))
                                .sum()
                        };
                        let val = anti(b) - anti(a);
                        return Some(format!(
                            "Integral from {} to {} = {}.",
                            fmt_num(a),
                            fmt_num(b),
                            fmt_num(val)
                        ));
                    }
                }
            }
        }
    }

    // Limits of polynomials/rationals: "limit of x^2 - 1 over x - 1
    // as x approaches 1" (= 2). Exact evaluation when the denominator
    // is nonzero at the point; otherwise sampled from both sides
    // (exact for removable singularities at eps ~ 1e-6/1e-7).
    if has(toks, "limit")
        && has(toks, "approaches")
    {
        let lim_i = toks.iter().position(|t| t == "limit").unwrap_or(0);
        let appr_i = toks.iter().position(|t| t == "approaches");
        if let Some(ai) = appr_i {
            let x0 = next_number_from(toks, ai + 1).map(|(v, _)| v);
            let mut start = lim_i + 1;
            if toks.get(start).map(|t| t.as_str()) == Some("of") {
                start += 1;
            }
            let mut end = ai;
            if let Some(rel) = toks[start..ai].iter().position(|t| t == "as") {
                end = start + rel;
            }
            if let Some(x0) = x0 {
                if end > start {
                    let expr = &toks[start..end];
                    let split = expr.iter().position(|t| t == "over" || t == "/");
                    let (num_toks, den_toks): (&[String], Option<&[String]>) = match split {
                        Some(si) => (&expr[..si], Some(&expr[si + 1..])),
                        None => (expr, None),
                    };
                    if let Some(num) = parse_poly(num_toks) {
                        let den = match den_toks {
                            Some(dt) => parse_poly(dt),
                            None => None,
                        };
                        let eval_poly = |coeffs: &[f64], x: f64| -> f64 {
                            coeffs
                                .iter()
                                .enumerate()
                                .map(|(p, c)| c * x.powi(p as i32))
                                .sum()
                        };
                        let eval = |x: f64| -> Option<f64> {
                            let d = match &den {
                                Some(dc) => eval_poly(dc, x),
                                None => 1.0,
                            };
                            if d == 0.0 {
                                None
                            } else {
                                Some(eval_poly(&num, x) / d)
                            }
                        };
                        let val = match eval(x0) {
                            Some(v) => Some(v),
                            None => {
                                let mut acc = 0.0f64;
                                let mut cnt = 0usize;
                                for eps in [1e-6f64, -1e-6, 1e-7, -1e-7] {
                                    if let Some(v) = eval(x0 + eps) {
                                        if v.is_finite() {
                                            acc += v;
                                            cnt += 1;
                                        }
                                    }
                                }
                                if cnt > 0 {
                                    Some(acc / cnt as f64)
                                } else {
                                    None
                                }
                            }
                        };
                        if let Some(v) = val {
                            return Some(format!(
                                "limit = {} (as x approaches {}).",
                                fmt_num(v),
                                fmt_num(x0)
                            ));
                        }
                    }
                }
            }
        }
    }

    // Sum & product.
    if has(toks, "sum") && has(toks, "product") {
        let s = number_after_is(toks, "sum");
        let p = number_after_is(toks, "product");
        if let (Some(s), Some(p)) = (s, p) {
            let disc = s * s - 4.0 * p;
            if disc < 0.0 {
                return Some(format!(
                    "No real numbers have sum {} and product {} (the discriminant {} − 4×{} is negative).",
                    fmt_num(s),
                    fmt_num(p),
                    fmt_num(s * s),
                    fmt_num(p)
                ));
            }
            let r = disc.sqrt();
            let x1 = (s - r) / 2.0;
            let x2 = (s + r) / 2.0;
            return Some(format!(
                "The numbers are {} and {} (check: {} + {} = {}, {} × {} = {}).",
                fmt_num(x1),
                fmt_num(x2),
                fmt_num(x1),
                fmt_num(x2),
                fmt_num(x1 + x2),
                fmt_num(x1),
                fmt_num(x2),
                fmt_num(x1 * x2)
            ));
        }
    }

    // Sum & difference.
    if has(toks, "sum") && has(toks, "difference") {
        let s = number_after_is(toks, "sum");
        let d = number_after_is(toks, "difference");
        if let (Some(s), Some(d)) = (s, d) {
            let big = (s + d) / 2.0;
            let small = (s - d) / 2.0;
            return Some(format!(
                "The numbers are {} and {} ({} + {} = {}, {} − {} = {}).",
                fmt_num(big),
                fmt_num(small),
                fmt_num(big),
                fmt_num(small),
                fmt_num(s),
                fmt_num(big),
                fmt_num(small),
                fmt_num(d)
            ));
        }
    }

    // Age: "X is k times as old as Y. In t years, X will be m times as old as Y."
    if let Some(a) = age_times_answer(toks) {
        return Some(a);
    }

    // Age: "X is k years older than Y; sum of their ages is S".
    if toks.windows(3).any(|w| w[0] == "years" && w[1] == "older" && w[2] == "than")
        && has(toks, "sum")
    {
        if let (Some(k), Some(s)) = (
            toks.iter()
                .position(|t| t == "older")
                .and_then(|idx| value_ending_before(toks, idx.saturating_sub(1))),
            number_after_is(toks, "sum"),
        ) {
            let younger = (s - k) / 2.0;
            return Some(format!(
                "The younger person is {} and the older is {} ({} + {} = {}, difference {}).",
                fmt_num(younger),
                fmt_num(younger + k),
                fmt_num(younger),
                fmt_num(younger + k),
                fmt_num(s),
                fmt_num(k)
            ));
        }
    }
    None
}

/// Number whose parse ends at token index `end_exclusive - 1`... i.e.
/// the value of the number immediately preceding token index `idx`
/// (used for "3 times" → find number ending where "times" begins).
fn value_ending_before(toks: &[String], idx: usize) -> Option<f64> {
    numbers_with_end(toks)
        .into_iter()
        .find(|(e, _)| *e == idx)
        .map(|(_, v)| v)
}

fn age_times_answer(toks: &[String]) -> Option<String> {
    let times_positions: Vec<usize> = toks
        .iter()
        .enumerate()
        .filter(|(_, t)| *t == "times")
        .map(|(i, _)| i)
        .collect();
    if times_positions.len() < 2 {
        return None;
    }
    let t1 = times_positions[0];
    let t2 = times_positions[1];
    // Both need "as old as" after them.
    let has_as_old_as = |i: usize| {
        i + 3 < toks.len()
            && toks[i + 1] == "as"
            && toks[i + 2] == "old"
            && toks[i + 3] == "as"
    };
    if !has_as_old_as(t1) || !has_as_old_as(t2) {
        return None;
    }
    let k = value_ending_before(toks, t1)?;
    let m = value_ending_before(toks, t2)?;
    // Years from now: "in <t> years"
    let in_idx = toks.iter().position(|t| t == "in")?;
    let (t_years, after) = next_number_from(toks, in_idx + 1)?;
    if !(after < toks.len() && toks[after].starts_with("year")) {
        return None;
    }
    // Names: token before "is" before first times; token after second "as".
    let is_idx = toks[..t1].iter().rposition(|t| t == "is")?;
    if is_idx == 0 {
        return None;
    }
    let name1 = toks[is_idx - 1].clone();
    if t1 + 4 >= toks.len() {
        return None;
    }
    let name2 = toks[t1 + 4].clone();
    if k == m {
        return None;
    }
    // k*B + t = m*(B + t)  ⇒  B = t*(m-1)/(k-m)
    let b = t_years * (m - 1.0) / (k - m);
    let a = k * b;
    if b <= 0.0 || a <= 0.0 {
        return None;
    }
    let n1 = title_word(&name1);
    let n2 = title_word(&name2);
    let k_s = fmt_num(k);
    let m_s = fmt_num(m);
    let t_s = fmt_num(t_years);
    let b_s = fmt_num(b);
    let a_s = fmt_num(a);
    let future_a = fmt_num(a + t_years);
    let future_b = fmt_num(b + t_years);
    Some(format!(
        "Let {n2}'s age be B. {n1} is {k_s}B, and in {t_s} years: {k_s}B + {t_s} = {m_s}(B + {t_s}), giving B = {b_s}. So {n1} is {a_s}, {n2} is {b_s}, and in {t_s} years they'll be {future_a} and {future_b} ({future_a} = {m_s} × {future_b})."
    ))
}

fn title_word(w: &str) -> String {
    let mut cs = w.chars();
    match cs.next() {
        Some(f) => f.to_uppercase().collect::<String>() + cs.as_str(),
        None => w.to_string(),
    }
}

/// Numbers immediately followed by a speed unit token ("km/h", "mph").
fn speed_values(toks: &[String]) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if let Some((v, next)) = parse_number_at(toks, i) {
            if next < toks.len() && (toks[next] == "km/h" || toks[next] == "mph" || toks[next] == "kmh") {
                out.push((v, toks[next].clone()));
                i = next + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// First number followed by a time word, converted to hours.
fn time_in_hours(toks: &[String]) -> Option<f64> {
    let mut i = 0;
    while i < toks.len() {
        if let Some((v, next)) = parse_number_at(toks, i) {
            if next < toks.len() {
                let u = toks[next].as_str();
                return match u {
                    "hours" | "hour" | "hrs" | "hr" => Some(v),
                    "minutes" | "minute" | "mins" | "min" => Some(v / 60.0),
                    "seconds" | "second" | "secs" | "sec" => Some(v / 3600.0),
                    _ => {
                        i = next;
                        continue;
                    }
                };
            }
        }
        i += 1;
    }
    None
}

fn motion_answer(toks: &[String]) -> Option<String> {
    let speeds = speed_values(toks);
    if speeds.is_empty() {
        return None;
    }
    // Meeting: two speeds + distance apart.
    if speeds.len() >= 2 && has(toks, "apart") {
        let dist = {
            let mut found = None;
            let mut i = 0;
            while i < toks.len() {
                if let Some((v, next)) = parse_number_at(toks, i) {
                    if next < toks.len()
                        && matches!(toks[next].as_str(), "km" | "kilometers" | "kilometres" | "miles" | "mile")
                    {
                        found = Some(v);
                        break;
                    }
                    i = next;
                    continue;
                }
                i += 1;
            }
            found
        };
        if let Some(d) = dist {
            let v = speeds[0].0 + speeds[1].0;
            if v > 0.0 {
                let t = d / v;
                return Some(format!(
                    "They approach at {} + {} = {} per hour, so they meet after {} hours ({} ÷ {} = {}).",
                    fmt_num(speeds[0].0),
                    fmt_num(speeds[1].0),
                    fmt_num(v),
                    fmt_num(t),
                    fmt_num(d),
                    fmt_num(v),
                    fmt_num(t)
                ));
            }
        }
    }
    // How long to cover a distance.
    if has(toks, "how") && has(toks, "long") {
        let dist = all_numbers(toks).into_iter().find(|v| {
            // a plain distance number: total numbers minus speeds isn't
            // reliable, so take the max candidate ≠ any speed.
            !speeds.iter().any(|(s, _)| *s == *v)
        });
        if let (Some(d), Some((v, _))) = (dist, speeds.first()) {
            if *v > 0.0 {
                let t = d / v;
                return Some(format!(
                    "Time = distance ÷ speed = {} ÷ {} = {} hours.",
                    fmt_num(d),
                    fmt_num(*v),
                    fmt_num(t)
                ));
            }
        }
    }
    // Distance = speed × time.
    if let (Some((v, unit)), Some(t)) = (speeds.first(), time_in_hours(toks)) {
        let dist_unit = if unit == "mph" { "miles" } else { "km" };
        return Some(format!(
            "Distance = speed × time = {} × {} = {} {}.",
            fmt_num(*v),
            fmt_num(t),
            fmt_num(v * t),
            dist_unit
        ));
    }
    None
}

fn work_answer(toks: &[String]) -> Option<String> {
    if !has(toks, "together") || !has(toks, "hours") {
        return None;
    }
    // Numbers immediately before "hour(s)".
    let mut times: Vec<f64> = Vec::new();
    for i in 0..toks.len() {
        if toks[i] == "hours" || toks[i] == "hour" {
            if let Some(v) = value_ending_before(toks, i) {
                if v > 0.0 {
                    times.push(v);
                }
            }
        }
    }
    if times.len() < 2 {
        return None;
    }
    let rate: f64 = times.iter().map(|t| 1.0 / t).sum();
    if rate <= 0.0 {
        return None;
    }
    let t = 1.0 / rate;
    let desc: Vec<String> = times.iter().map(|x| format!("1/{}", fmt_num(*x))).collect();
    Some(format!(
        "Working together their rates add: {} = {} of the job per hour, so together they take {} hours.",
        desc.join(" + "),
        fmt_num(rate),
        fmt_num(t)
    ))
}

// ---------------------------------------------------------------------------
// Trigonometry evaluation: "sin of 30 degrees", "arcsin of 0.5 in degrees"
// ---------------------------------------------------------------------------

fn trig_answer(lower: &str, toks: &[String]) -> Option<String> {
    let degrees = lower.contains("degrees") || lower.contains("degree") || lower.contains('\u{00b0}');
    const NAMES: &[&str] = &[
        "arcsin", "arccos", "arctan", "asin", "acos", "atan", "sinh", "cosh", "tanh",
        "sin", "cos", "tan",
    ];
    for (i, t) in toks.iter().enumerate() {
        for name in NAMES {
            let arg: Option<f64> = if t == name {
                next_number_from(toks, i + 1).map(|(v, _)| v)
            } else if let Some(rest) = t.strip_prefix(name) {
                let rest = rest.trim_start_matches('(');
                parse_digit_token(rest)
            } else {
                None
            };
            let Some(x) = arg else { continue };
            let canon = match *name {
                "arcsin" => "asin",
                "arccos" => "acos",
                "arctan" => "atan",
                other => other,
            };
            let radians = if degrees && !canon.starts_with("a") && !canon.ends_with('h') {
                x * PI / 180.0
            } else {
                x
            };
            let val = match canon {
                "sin" => radians.sin(),
                "cos" => radians.cos(),
                "tan" => radians.tan(),
                "sinh" => x.sinh(),
                "cosh" => x.cosh(),
                "tanh" => x.tanh(),
                "asin" => {
                    let v = x.asin();
                    if degrees { v * 180.0 / PI } else { v }
                }
                "acos" => {
                    let v = x.acos();
                    if degrees { v * 180.0 / PI } else { v }
                }
                "atan" => {
                    let v = x.atan();
                    if degrees { v * 180.0 / PI } else { v }
                }
                _ => continue,
            };
            if !val.is_finite() {
                return None;
            }
            let unit = if degrees { "\u{00b0}" } else { "" };
            return Some(format!("{}({}{}) = {}", canon, fmt_num(x), unit, fmt_num(val)));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Logarithms and powers: "log base 2 of 64", "2 to the power of 10"
// ---------------------------------------------------------------------------

fn log_power_answer(toks: &[String]) -> Option<String> {
    // nth root: "5th root of 3125", "cube root of 27", "square root of 144".
    if has(toks, "root") {
        let x = number_after(toks, "of");
        let n = if has(toks, "cube") {
            Some(3.0)
        } else if has(toks, "square") {
            Some(2.0)
        } else {
            toks.iter().find_map(|t| ordinal_value(t))
        };
        if let (Some(x), Some(n)) = (x, n) {
            if x >= 0.0 && n > 0.0 {
                return Some(format!(
                    "{} root of {} = {}.",
                    fmt_num(n),
                    fmt_num(x),
                    fmt_num(x.powf(1.0 / n))
                ));
            }
        }
    }
    // log10 of X (token "log10")
    for (i, t) in toks.iter().enumerate() {
        if t == "log10" || t.starts_with("log10") {
            if let Some((x, _)) = next_number_from(toks, i + 1) {
                if x > 0.0 {
                    return Some(format!("log10({}) = {}", fmt_num(x), fmt_num(x.log10())));
                }
            }
        }
    }
    // log base B of X — requires the word "log" too, so plain
    // uses of "base" (triangle base, base salary...) don't fire.
    if has(toks, "log") && has(toks, "base") {
        let base_idx = toks.iter().position(|t| t == "base").unwrap_or(0);
        if let Some((b, bend)) = next_number_from(toks, base_idx + 1) {
            if let Some((x, _)) = next_number_from(toks, bend) {
                if b > 0.0 && b != 1.0 && x > 0.0 {
                    return Some(format!(
                        "log base {} of {} = {}",
                        fmt_num(b),
                        fmt_num(x),
                        fmt_num(x.ln() / b.ln())
                    ));
                }
            }
        }
        return None;
    }
    // ln of X / natural log of X
    if has(toks, "ln") || (has(toks, "natural") && has(toks, "log")) {
        let kw = if has(toks, "ln") { "ln" } else { "log" };
        if let Some(x) = number_after(toks, kw) {
            if x > 0.0 {
                return Some(format!("ln({}) = {}", fmt_num(x), fmt_num(x.ln())));
            }
        }
        return None;
    }
    // log of X (base 10)
    if has(toks, "log") {
        if let Some(x) = number_after(toks, "log") {
            if x > 0.0 {
                return Some(format!("log10({}) = {}", fmt_num(x), fmt_num(x.log10())));
            }
        }
        return None;
    }
    // Powers.
    if has(toks, "power") {
        let pidx = toks.iter().position(|t| t == "power")?;
        // "e to the power of n"
        let is_euler = pidx >= 3
            && toks[pidx - 3] == "e"
            && toks[pidx - 2] == "to"
            && toks[pidx - 1] == "the";
        let exp_from = if toks.get(pidx + 1).map(|t| t.as_str()) == Some("of") {
            pidx + 2
        } else {
            pidx + 1
        };
        let b = next_number_from(toks, exp_from).map(|(v, _)| v)?;
        let a = if is_euler {
            std::f64::consts::E
        } else {
            if pidx < 2 {
                return None;
            }
            value_ending_before(toks, pidx - 2)?
        };
        let v = a.powf(b);
        if !v.is_finite() {
            return None;
        }
        let a_disp = if is_euler { "e".to_string() } else { fmt_num(a) };
        return Some(format!(
            "{} to the power of {} = {}",
            a_disp,
            fmt_num(b),
            fmt_num(v)
        ));
    }
    if has(toks, "raised") {
        let ridx = toks.iter().position(|t| t == "raised")?;
        let b = next_number_from(toks, ridx + 1).map(|(v, _)| v)?;
        let a = value_ending_before(toks, ridx)?;
        let v = a.powf(b);
        if v.is_finite() {
            return Some(format!(
                "{} raised to {} = {}",
                fmt_num(a),
                fmt_num(b),
                fmt_num(v)
            ));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Series and sequences: triangular sums, arithmetic/geometric
// ---------------------------------------------------------------------------

fn ordinal_value(t: &str) -> Option<f64> {
    let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() == t.len() {
        return None;
    }
    match &t[digits.len()..] {
        "st" | "nd" | "rd" | "th" => digits.parse().ok(),
        _ => None,
    }
}

fn series_answer(toks: &[String]) -> Option<String> {
    // Sum of first n odd numbers = n^2.
    if has(toks, "sum") && has(toks, "odd") {
        if let Some(n) = number_after(toks, "first") {
            return Some(format!(
                "The sum of the first {} odd numbers is {}^2 = {}.",
                fmt_num(n),
                fmt_num(n),
                fmt_num(n * n)
            ));
        }
    }
    // Sum of first n natural numbers = n(n+1)/2.
    if has(toks, "sum")
        && (has(toks, "natural") || has(toks, "consecutive") || has(toks, "integers"))
    {
        if let Some(n) = number_after(toks, "first") {
            return Some(format!(
                "1 + 2 + ... + {} = {} \u{00d7} ({} + 1) / 2 = {}.",
                fmt_num(n),
                fmt_num(n),
                fmt_num(n),
                fmt_num(n * (n + 1.0) / 2.0)
            ));
        }
    }
    let arith = has(toks, "arithmetic");
    let geo = has(toks, "geometric");
    if !arith && !geo {
        return None;
    }
    let a = number_after(toks, "term")
        .or_else(|| number_after(toks, "starting"))
        .or_else(|| number_after(toks, "starts"))
        .or_else(|| all_numbers(toks).into_iter().next())?;
    // count of terms: number right before a "terms" token.
    let n_count = toks.iter().position(|t| t == "terms").and_then(|i| value_ending_before(toks, i));
    let ordinal = toks.iter().find_map(|t| ordinal_value(t));
    if arith {
        let d = number_after(toks, "difference")?;
        if has(toks, "sum") {
            let n = n_count?;
            let sum = n / 2.0 * (2.0 * a + (n - 1.0) * d);
            return Some(format!(
                "Sum = n/2 \u{00d7} (2a + (n\u{2212}1)d) = {}/2 \u{00d7} (2\u{00d7}{} + {}\u{00d7}{}) = {}.",
                fmt_num(n),
                fmt_num(a),
                fmt_num(n - 1.0),
                fmt_num(d),
                fmt_num(sum)
            ));
        }
        if let Some(n) = ordinal {
            let term = a + (n - 1.0) * d;
            return Some(format!(
                "Term {} = a + (n\u{2212}1)d = {} + {}\u{00d7}{} = {}.",
                fmt_num(n),
                fmt_num(a),
                fmt_num(n - 1.0),
                fmt_num(d),
                fmt_num(term)
            ));
        }
        return None;
    }
    // geometric
    let r = number_after(toks, "ratio")?;
    if has(toks, "sum") {
        let n = n_count?;
        let sum = if (r - 1.0).abs() < 1e-12 {
            a * n
        } else {
            a * (r.powf(n) - 1.0) / (r - 1.0)
        };
        return Some(format!(
            "Sum = a(r^n \u{2212} 1)/(r \u{2212} 1) = {} \u{00d7} ({}^{} \u{2212} 1)/({} \u{2212} 1) = {}.",
            fmt_num(a),
            fmt_num(r),
            fmt_num(n),
            fmt_num(r),
            fmt_num(sum)
        ));
    }
    if let Some(n) = ordinal {
        let term = a * r.powf(n - 1.0);
        return Some(format!(
            "Term {} = a \u{00d7} r^(n\u{2212}1) = {} \u{00d7} {}^{} = {}.",
            fmt_num(n),
            fmt_num(a),
            fmt_num(r),
            fmt_num(n - 1.0),
            fmt_num(term)
        ));
    }
    None
}

// ---------------------------------------------------------------------------
// Physics numerics: energy, momentum, force, waves, projectiles, circuits
// ---------------------------------------------------------------------------

const G_ACCEL: f64 = 9.81;

fn numbers_before_unit(toks: &[String], units: &[&str]) -> Vec<f64> {
    let mut out = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if units.contains(&t.as_str()) {
            if let Some(v) = value_ending_before(toks, i) {
                out.push(v);
            }
        }
    }
    out
}

fn velocities_ms(toks: &[String]) -> Vec<f64> {
    let mut out = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if t == "m/s" {
            if let Some(v) = value_ending_before(toks, i) {
                out.push(v);
            }
        } else if t == "km/h" {
            if let Some(v) = value_ending_before(toks, i) {
                out.push(v / 3.6);
            }
        }
    }
    out
}

fn physics_answer(toks: &[String]) -> Option<String> {
    let masses = numbers_before_unit(toks, &["kg", "kilogram", "kilograms"]);
    let speeds = velocities_ms(toks);

    // Round-trip average speed (harmonic mean over equal distances).
    if has(toks, "average")
        && has(toks, "speed")
        && (has(toks, "back") || has(toks, "return") || has(toks, "returning") || has(toks, "round"))
    {
        let sv = speed_values(toks);
        if sv.len() >= 2 {
            let (a, ua) = sv[0].clone();
            let (b, _ub) = sv[1].clone();
            if a > 0.0 && b > 0.0 {
                let v = 2.0 * a * b / (a + b);
                return Some(format!(
                    "For equal distances each way the average speed is the harmonic mean: 2 \u{00d7} {} \u{00d7} {} / ({} + {}) = {} {}.",
                    fmt_num(a),
                    fmt_num(b),
                    fmt_num(a),
                    fmt_num(b),
                    fmt_num(v),
                    ua
                ));
            }
        }
    }

    // Simple speed = distance / time: "a car travels 150 km in 3 hours".
    if has(toks, "speed")
        && (has(toks, "travels")
            || has(toks, "traveled")
            || has(toks, "travelled")
            || has(toks, "covers")
            || has(toks, "distance"))
    {
        let dist = numbers_before_unit(toks, &["km", "kilometers", "kilometres"])
            .into_iter()
            .next()
            .or_else(|| {
                numbers_before_unit(toks, &["miles", "mile"])
                    .into_iter()
                    .next()
            });
        let t = time_in_hours(toks);
        if let (Some(d), Some(t)) = (dist, t) {
            if t > 0.0 {
                let unit = if has(toks, "miles") || has(toks, "mile") {
                    "mph"
                } else {
                    "km/h"
                };
                return Some(format!(
                    "speed = {} / {} = {} {}.",
                    fmt_num(d),
                    fmt_num(t),
                    fmt_num(d / t),
                    unit
                ));
            }
        }
    }

    // Radioactive decay: amount * (1/2)^(t / half-life).
    if (has(toks, "half-life") || (has(toks, "half") && has(toks, "life")))
        && has(toks, "remains")
    {
        let ns = all_numbers(toks);
        if ns.len() >= 3 {
            let (hl, amt, t) = (ns[0], ns[1], ns[2]);
            if hl > 0.0 {
                let left = amt * 0.5f64.powf(t / hl);
                return Some(format!(
                    "{} \u{00d7} (1/2)^({}/{}) = {} grams remain.",
                    fmt_num(amt),
                    fmt_num(t),
                    fmt_num(hl),
                    fmt_num(left)
                ));
            }
        }
    }

    // Pendulum period T = 2pi*sqrt(L/g).
    if has(toks, "pendulum") {
        let len = number_after(toks, "length").or_else(|| {
            numbers_before_unit(toks, &["meters", "metres", "meter", "metre", "m"])
                .into_iter()
                .next()
        });
        if let Some(l) = len {
            if l > 0.0 {
                let t = 2.0 * PI * (l / G_ACCEL).sqrt();
                return Some(format!(
                    "T = 2\u{03c0}\u{221a}(L/g) = 2\u{03c0}\u{221a}({}/{}) = {} s.",
                    fmt_num(l),
                    fmt_num(G_ACCEL),
                    fmt_num(t)
                ));
            }
        }
        return None;
    }

    // Density = mass / volume.
    if has(toks, "density") {
        let mass = number_after(toks, "mass").or_else(|| masses.first().copied());
        let vol = number_after(toks, "volume").or_else(|| {
            numbers_before_unit(toks, &["litres", "liters", "litre", "liter", "l"])
                .into_iter()
                .next()
        });
        if let (Some(m), Some(v)) = (mass, vol) {
            if v > 0.0 {
                return Some(format!(
                    "density = {} / {} = {} kg/m\u{00b3}.",
                    fmt_num(m),
                    fmt_num(v),
                    fmt_num(m / v)
                ));
            }
        }
        return None;
    }

    // Inelastic collision (sticks together).
    if toks.iter().any(|t| t.starts_with("collid")) && masses.len() >= 2 {
        let v2 = if speeds.len() >= 2 {
            speeds[1]
        } else if has(toks, "rest") || has(toks, "stationary") {
            0.0
        } else {
            return None;
        };
        let v1 = speeds.first().copied().unwrap_or(0.0);
        let total_m = masses[0] + masses[1];
        if total_m > 0.0 {
            let vf = (masses[0] * v1 + masses[1] * v2) / total_m;
            return Some(format!(
                "Momentum is conserved: ({} \u{00d7} {} + {} \u{00d7} {}) / ({} + {}) = {} m/s.",
                fmt_num(masses[0]),
                fmt_num(v1),
                fmt_num(masses[1]),
                fmt_num(v2),
                fmt_num(masses[0]),
                fmt_num(masses[1]),
                fmt_num(vf)
            ));
        }
        return None;
    }

    // Gravitational force F = G m1 m2 / r^2.
    if has(toks, "gravitational") && masses.len() >= 2 {
        let dist = numbers_before_unit(toks, &["meters", "metres", "meter", "metre"])
            .into_iter()
            .next()
            .or_else(|| numbers_before_unit(toks, &["m"]).into_iter().next());
        if let Some(r) = dist {
            if r > 0.0 {
                let f = 6.674e-11 * masses[0] * masses[1] / (r * r);
                return Some(format!(
                    "F = G\u{00b7}m1\u{00b7}m2/r\u{00b2} = 6.674\u{00d710}\u{2212}\u{00b9}\u{00b9} \u{00d7} {} \u{00d7} {} / {}^2 = {:.6e} N.",
                    fmt_num(masses[0]),
                    fmt_num(masses[1]),
                    fmt_num(r),
                    f
                ));
            }
        }
        return None;
    }

    // Kinetic energy.
    if has(toks, "kinetic") {
        if let (Some(&m), Some(&v)) = (masses.first(), speeds.first()) {
            let ke = 0.5 * m * v * v;
            return Some(format!(
                "KE = \u{00bd}mv\u{00b2} = 0.5 \u{00d7} {} \u{00d7} {}^2 = {} J.",
                fmt_num(m),
                fmt_num(v),
                fmt_num(ke)
            ));
        }
        return None;
    }

    // Potential energy.
    if has(toks, "potential") {
        let h = number_after(toks, "height")
            .or_else(|| numbers_before_unit(toks, &["meters", "metres", "meter", "metre", "m"]).into_iter().next());
        if let (Some(&m), Some(h)) = (masses.first(), h) {
            let pe = m * G_ACCEL * h;
            return Some(format!(
                "PE = mgh = {} \u{00d7} {} \u{00d7} {} = {} J.",
                fmt_num(m),
                fmt_num(G_ACCEL),
                fmt_num(h),
                fmt_num(pe)
            ));
        }
        return None;
    }

    // Momentum.
    if has(toks, "momentum") {
        if let (Some(&m), Some(&v)) = (masses.first(), speeds.first()) {
            return Some(format!(
                "p = mv = {} \u{00d7} {} = {} kg\u{00b7}m/s.",
                fmt_num(m),
                fmt_num(v),
                fmt_num(m * v)
            ));
        }
        return None;
    }

    // Projectile range.
    if has(toks, "projectile") && has(toks, "range") {
        let v = speeds.first().copied()?;
        let angle = number_after(toks, "angle")
            .or_else(|| numbers_before_unit(toks, &["degrees", "degree"]).into_iter().next())?;
        let theta = if has(toks, "degrees") || has(toks, "degree") || angle > 7.0 {
            angle * PI / 180.0
        } else {
            angle
        };
        let r = v * v * (2.0 * theta).sin() / G_ACCEL;
        return Some(format!(
            "Range = v\u{00b2}\u{00b7}sin(2\u{03b8})/g = {}^2 \u{00d7} sin(2\u{00d7}{}) / {} = {} m.",
            fmt_num(v),
            fmt_num(theta * 180.0 / PI),
            fmt_num(G_ACCEL),
            fmt_num(r)
        ));
    }

    // Free fall.
    if toks.iter().any(|t| t.starts_with("fall") || t.starts_with("drop")) {
        let t = numbers_before_unit(toks, &["seconds", "second"]).into_iter().next()
            .or_else(|| number_after(toks, "for"))?;
        if has(toks, "speed") || has(toks, "velocity") || toks.iter().any(|t| t.starts_with("fast")) {
            let v = G_ACCEL * t;
            return Some(format!(
                "v = gt = {} \u{00d7} {} = {} m/s.",
                fmt_num(G_ACCEL),
                fmt_num(t),
                fmt_num(v)
            ));
        }
        let d = 0.5 * G_ACCEL * t * t;
        return Some(format!(
            "d = \u{00bd}gt\u{00b2} = 0.5 \u{00d7} {} \u{00d7} {}^2 = {} m.",
            fmt_num(G_ACCEL),
            fmt_num(t),
            fmt_num(d)
        ));
    }

    // Work-energy: W = F \u{00d7} d (constant force along the displacement).
    if has(toks, "work") {
        let force = numbers_before_unit(toks, &["newtons", "newton"]).into_iter().next();
        let dist = numbers_before_unit(toks, &["meters", "metres", "meter", "metre"]).into_iter().next()
            .or_else(|| number_after(toks, "over"));
        if let (Some(f), Some(d)) = (force, dist) {
            return Some(format!(
                "W = F \u{00d7} d = {} \u{00d7} {} = {} J.",
                fmt_num(f),
                fmt_num(d),
                fmt_num(f * d)
            ));
        }
    }

    // Acceleration from force and mass: a = F/m.
    if has(toks, "acceleration") {
        let f = number_after(toks, "force").or_else(|| {
            numbers_before_unit(toks, &["newtons", "newton"])
                .into_iter()
                .next()
        });
        if let (Some(&m), Some(f)) = (masses.first(), f) {
            if m > 0.0 {
                return Some(format!(
                    "a = F/m = {} / {} = {} m/s\u{00b2}.",
                    fmt_num(f),
                    fmt_num(m),
                    fmt_num(f / m)
                ));
            }
        }
    }

    // Newton's second law F = ma.
    if has(toks, "force") {
        let accel = toks.iter().position(|t| t.contains("m/s") && t != "m/s")
            .and_then(|i| value_ending_before(toks, i));
        if let (Some(&m), Some(a)) = (masses.first(), accel) {
            return Some(format!(
                "F = ma = {} \u{00d7} {} = {} N.",
                fmt_num(m),
                fmt_num(a),
                fmt_num(m * a)
            ));
        }
    }

    // Ohm's law and electrical power.
    let ohms = numbers_before_unit(toks, &["ohm", "ohms"]).into_iter().next();
    let amps = numbers_before_unit(toks, &["amps", "amp", "amperes", "ampere"]).into_iter().next();
    let volts = numbers_before_unit(toks, &["volts", "volt"]).into_iter().next();
    if has(toks, "power") {
        if let (Some(v), Some(i)) = (volts, amps) {
            return Some(format!(
                "P = VI = {} \u{00d7} {} = {} W.",
                fmt_num(v),
                fmt_num(i),
                fmt_num(v * i)
            ));
        }
        if let (Some(i), Some(r)) = (amps, ohms) {
            return Some(format!(
                "P = I\u{00b2}R = {}^2 \u{00d7} {} = {} W.",
                fmt_num(i),
                fmt_num(r),
                fmt_num(i * i * r)
            ));
        }
    }
    if has(toks, "ohm") {
        if let (Some(r), Some(i)) = (ohms, amps) {
            return Some(format!(
                "V = IR = {} \u{00d7} {} = {} V.",
                fmt_num(i),
                fmt_num(r),
                fmt_num(i * r)
            ));
        }
        return None;
    }

    // Waves: v = f\u{03bb}, T = 1/f.
    if has(toks, "wavelength") && has(toks, "frequency") {
        let lam = number_after(toks, "wavelength")?;
        let f = number_after(toks, "frequency")?;
        return Some(format!(
            "v = f\u{03bb} = {} \u{00d7} {} = {} m/s.",
            fmt_num(f),
            fmt_num(lam),
            fmt_num(f * lam)
        ));
    }
    if has(toks, "period") && has(toks, "frequency") {
        let f = number_after(toks, "frequency")?;
        if f != 0.0 {
            return Some(format!(
                "T = 1/f = 1/{} = {} s.",
                fmt_num(f),
                fmt_num(1.0 / f)
            ));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Chemistry numerics: molar mass, pH, ideal gas, dilution
// ---------------------------------------------------------------------------

fn atomic_mass(sym: &str) -> Option<f64> {
    Some(match sym {
        "H" => 1.008, "He" => 4.003, "Li" => 6.94, "Be" => 9.012, "B" => 10.81,
        "C" => 12.011, "N" => 14.007, "O" => 15.999, "F" => 18.998, "Ne" => 20.180,
        "Na" => 22.990, "Mg" => 24.305, "Al" => 26.982, "Si" => 28.085, "P" => 30.974,
        "S" => 32.06, "Cl" => 35.45, "Ar" => 39.948, "K" => 39.098, "Ca" => 40.078,
        "Cr" => 51.996, "Mn" => 54.938, "Fe" => 55.845, "Co" => 58.933, "Ni" => 58.693,
        "Cu" => 63.546, "Zn" => 65.38, "Br" => 79.904, "Ag" => 107.868, "Sn" => 118.71,
        "I" => 126.904, "Ba" => 137.33, "Pt" => 195.08, "Au" => 196.967, "Hg" => 200.592,
        "Pb" => 207.2, "U" => 238.029,
        _ => return None,
    })
}

fn formula_mass(s: &str) -> Option<f64> {
    fn parse_count(chars: &[char], i: &mut usize) -> f64 {
        let mut n = 0.0;
        let mut seen = false;
        while *i < chars.len() && chars[*i].is_ascii_digit() {
            n = n * 10.0 + (chars[*i] as u8 - b'0') as f64;
            seen = true;
            *i += 1;
        }
        if seen { n } else { 1.0 }
    }
    fn parse_group(chars: &[char], i: &mut usize, mass: &mut f64) -> Option<()> {
        while *i < chars.len() {
            let c = chars[*i];
            if c == ')' {
                break;
            }
            if c == '(' {
                *i += 1;
                let mut inner = 0.0;
                parse_group(chars, i, &mut inner)?;
                if *i >= chars.len() || chars[*i] != ')' {
                    return None;
                }
                *i += 1;
                let n = parse_count(chars, i);
                *mass += inner * n;
            } else if c.is_ascii_uppercase() {
                let mut sym = String::new();
                sym.push(c);
                *i += 1;
                if *i < chars.len() && chars[*i].is_ascii_lowercase() {
                    sym.push(chars[*i]);
                    *i += 1;
                }
                let am = atomic_mass(&sym)?;
                let n = parse_count(chars, i);
                *mass += am * n;
            } else {
                return None;
            }
        }
        Some(())
    }
    let chars: Vec<char> = s.chars().collect();
    let mut m = 0.0;
    let mut i = 0;
    parse_group(&chars, &mut i, &mut m)?;
    if i != chars.len() || m <= 0.0 {
        return None;
    }
    Some(m)
}

fn parse_conc_token(t: &str) -> Option<f64> {
    if let Some(rest) = t.strip_prefix("10^") {
        let e: i32 = rest.parse().ok()?;
        return Some(10f64.powi(e));
    }
    parse_digit_token(t)
}

fn chemistry_answer(toks: &[String], raw: &str) -> Option<String> {
    // Molar mass from a formula in the original-case text.
    if has(toks, "molar") || has(toks, "molecular") && has(toks, "mass") {
        for cand in raw.split_whitespace() {
            let cand = cand.trim_matches(|c: char| !c.is_alphanumeric() && c != '(' && c != ')');
            if cand.is_empty()
                || cand.len() > 16
                || !cand.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false)
            {
                continue;
            }
            if let Some(m) = formula_mass(cand) {
                return Some(format!(
                    "The molar mass of {} is {} g/mol.",
                    cand,
                    fmt_num((m * 1000.0).round() / 1000.0)
                ));
            }
        }
        return None;
    }

    // pH from hydrogen-ion concentration.
    if has(toks, "ph") {
        let conc = number_after(toks, "concentration")
            .and_then(|v| {
                // number_after uses parse_number_at; "10^-4" tokens
                // fail there, so also scan raw tokens below.
                Some(v)
            })
            .or_else(|| {
                toks.iter().find_map(|t| parse_conc_token(t))
            });
        if let Some(c) = conc {
            if c > 0.0 {
                let ph = -c.log10();
                return Some(format!(
                    "pH = -log10({}) = {}.",
                    fmt_num(c),
                    fmt_num(ph)
                ));
            }
        }
        return None;
    }

    // Molarity = moles / litres.
    if has(toks, "molarity") {
        let n = numbers_before_unit(toks, &["moles", "mole"])
            .into_iter()
            .next();
        let v = numbers_before_unit(toks, &["liters", "litres", "liter", "litre", "l"])
            .into_iter()
            .next();
        if let (Some(n), Some(v)) = (n, v) {
            if v > 0.0 {
                return Some(format!(
                    "molarity = {} / {} = {} M.",
                    fmt_num(n),
                    fmt_num(v),
                    fmt_num(n / v)
                ));
            }
        }
        return None;
    }

    // Dilution M1V1 = M2V2 (stock is the stronger concentration).
    if toks.iter().any(|t| t.starts_with("dilut")) {
        let v1 = numbers_before_unit(toks, &["ml", "milliliters", "millilitres", "l", "liters", "litres"])
            .into_iter().next();
        let concs: Vec<f64> = toks.iter().filter_map(|t| parse_digit_token(t)).collect();
        if let Some(v1) = v1 {
            let others: Vec<f64> = concs.into_iter().filter(|v| *v != v1).collect();
            if others.len() >= 2 {
                let m1 = others.iter().cloned().fold(f64::MIN, f64::max);
                let m2 = others.iter().cloned().fold(f64::MAX, f64::min);
                if m2 > 0.0 && m1 > m2 {
                    let v2 = m1 * v1 / m2;
                    return Some(format!(
                        "M1V1 = M2V2 \u{21d2} V2 = {} \u{00d7} {} / {} = {} ml.",
                        fmt_num(m1),
                        fmt_num(v1),
                        fmt_num(m2),
                        fmt_num(v2)
                    ));
                }
            }
        }
        return None;
    }

    // Moles from mass: "how many moles of water are in 36 grams".
    if has(toks, "moles") && !has(toks, "pressure") {
        let mass_g = numbers_before_unit(toks, &["grams", "gram", "g"])
            .into_iter()
            .next();
        if let Some(mg) = mass_g {
            let mut mm: Option<f64> = None;
            if has(toks, "water") {
                mm = Some(18.015);
            } else {
                for cand in raw.split_whitespace() {
                    let cand = cand.trim_matches(|c: char| {
                        !c.is_alphanumeric() && c != '(' && c != ')'
                    });
                    if cand.len() > 16
                        || !cand
                            .chars()
                            .next()
                            .map(|c| c.is_ascii_uppercase())
                            .unwrap_or(false)
                    {
                        continue;
                    }
                    if let Some(m) = formula_mass(cand) {
                        mm = Some(m);
                        break;
                    }
                }
            }
            if let Some(m) = mm {
                if m > 0.0 {
                    return Some(format!(
                        "moles = {} g / {} g/mol = {}.",
                        fmt_num(mg),
                        fmt_num(m),
                        fmt_num(mg / m)
                    ));
                }
            }
        }
    }

    // Grams from moles (reverse of the block above):
    // "how many grams are in 2 moles of CO2".
    if has(toks, "moles") && !has(toks, "pressure") {
        let n_mol = numbers_before_unit(toks, &["moles", "mole"])
            .into_iter()
            .next();
        if let Some(n) = n_mol {
            let mut mm: Option<f64> = None;
            if has(toks, "water") {
                mm = Some(18.015);
            } else {
                for cand in raw.split_whitespace() {
                    let cand = cand.trim_matches(|c: char| {
                        !c.is_alphanumeric() && c != '(' && c != ')'
                    });
                    if cand.len() > 16
                        || !cand
                            .chars()
                            .next()
                            .map(|c| c.is_ascii_uppercase())
                            .unwrap_or(false)
                    {
                        continue;
                    }
                    if let Some(m) = formula_mass(cand) {
                        mm = Some(m);
                        break;
                    }
                }
            }
            if let Some(m) = mm {
                return Some(format!(
                    "{} moles \u{00d7} {} g/mol = {} grams.",
                    fmt_num(n),
                    fmt_num(m),
                    fmt_num(n * m)
                ));
            }
        }
    }

    // Mixing solutions: weighted-average concentration.
    if toks.iter().any(|t| t.starts_with("mix")) {
        let vols = numbers_before_unit(toks, &["ml", "milliliters", "millilitres"]);
        let pcts: Vec<f64> = toks
            .iter()
            .filter(|t| t.ends_with('%'))
            .filter_map(|t| parse_digit_token(t))
            .collect();
        if vols.len() >= 2 && pcts.len() >= 2 {
            let total_v: f64 = vols.iter().take(2).sum();
            if total_v > 0.0 {
                let c = (vols[0] * pcts[0] + vols[1] * pcts[1]) / total_v;
                return Some(format!(
                    "Resulting concentration = ({} \u{00d7} {} + {} \u{00d7} {}) / {} = {}%.",
                    fmt_num(vols[0]),
                    fmt_num(pcts[0]),
                    fmt_num(vols[1]),
                    fmt_num(pcts[1]),
                    fmt_num(total_v),
                    fmt_num(c)
                ));
            }
        }
    }

    // Ideal gas law P = nRT/V.
    if has(toks, "moles") && has(toks, "pressure") {
        let n = numbers_before_unit(toks, &["moles", "mole"]).into_iter().next();
        let vol_l = numbers_before_unit(toks, &["litres", "liters", "litre", "liter", "l"]).into_iter().next();
        let temp = numbers_before_unit(toks, &["kelvin", "k"]).into_iter().next()
            .or_else(|| number_after(toks, "at"));
        if let (Some(n), Some(v), Some(t)) = (n, vol_l, temp) {
            if has(toks, "atm") || has(toks, "atmospheres") {
                let p = n * 0.082057 * t / v;
                return Some(format!(
                    "PV = nRT \u{21d2} P = {} \u{00d7} 0.082057 \u{00d7} {} / {} = {} atm.",
                    fmt_num(n),
                    fmt_num(t),
                    fmt_num(v),
                    fmt_num(p)
                ));
            }
            let p = n * 8.314 * t / (v / 1000.0);
            return Some(format!(
                "PV = nRT \u{21d2} P = {} \u{00d7} 8.314 \u{00d7} {} / {} (in m\u{00b3}) = {} Pa.",
                fmt_num(n),
                fmt_num(t),
                fmt_num(v),
                fmt_num(p)
            ));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Genetics: single-gene Punnett probabilities (needs original case)
// ---------------------------------------------------------------------------

fn genetics_answer(lower: &str, raw: &str) -> Option<String> {
    if !lower.contains("probability") {
        return None;
    }
    let geno = |t: &str| matches!(t, "AA" | "Aa" | "aA" | "aa");
    let gs: Vec<String> = raw
        .split_whitespace()
        .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
        .filter(|t| geno(t))
        .collect();
    if gs.len() < 2 {
        return None;
    }
    let allele_p = |g: &str| {
        let a = g.chars().filter(|c| *c == 'A').count() as f64 / 2.0;
        let b = g.chars().filter(|c| *c == 'a').count() as f64 / 2.0;
        (a, b)
    };
    let (a1, b1) = allele_p(&gs[0]);
    let (a2, b2) = allele_p(&gs[1]);
    let p_aa_dom = a1 * a2;
    let p_aa_rec = b1 * b2;
    let p_het = 1.0 - p_aa_dom - p_aa_rec;
    let (label, p) = if lower.contains("carrier") || lower.contains("heterozygous") {
        ("heterozygous carrier (Aa)", p_het)
    } else if lower.contains("homozygous dominant") {
        ("homozygous dominant (AA)", p_aa_dom)
    } else if lower.contains("recessive") {
        ("homozygous recessive (aa)", p_aa_rec)
    } else if lower.contains("dominant") {
        ("showing the dominant trait (AA or Aa)", p_aa_dom + p_het)
    } else {
        return None;
    };
    // All single-gene crosses give quarters; show a reduced fraction.
    let quarters = (p * 4.0).round() as i64;
    let frac = if quarters == 0 {
        "0".to_string()
    } else if quarters == 4 {
        "1".to_string()
    } else {
        let g = gcd_i64(quarters, 4);
        format!("{}/{}", quarters / g, 4 / g)
    };
    Some(format!(
        "For {} \u{00d7} {}, the probability of a {} offspring is {} ({}).",
        gs[0],
        gs[1],
        label,
        frac,
        fmt_num(p)
    ))
}

// ---------------------------------------------------------------------------
// Entry point 1: specific word problems
// ---------------------------------------------------------------------------

fn mod_pow(base: i64, exp: i64, m: i64) -> i64 {
    let mm = m as i128;
    let mut result: i128 = 1 % mm;
    let mut b: i128 = base.rem_euclid(m) as i128;
    let mut e = exp;
    while e > 0 {
        if e & 1 == 1 {
            result = result * b % mm;
        }
        b = b * b % mm;
        e >>= 1;
    }
    result as i64
}

/// Modular arithmetic and number-base conversions:
/// "100 mod 7", "7 to the power of 100 mod 13",
/// "255 in binary", "binary 11111111 in decimal", hex conversions.
fn base_mod_answer(toks: &[String]) -> Option<String> {
    if has(toks, "mod") || (has(toks, "remainder") && has(toks, "divided")) {
        let ns = int_numbers(toks);
        if ns.len() >= 3 && (has(toks, "power") || has(toks, "raised")) {
            let (a, e, m) = (ns[0], ns[1], ns[2]);
            if m > 1 && e >= 0 {
                return Some(format!("{}^{} mod {} = {}.", a, e, m, mod_pow(a, e, m)));
            }
        }
        if ns.len() >= 2 && ns[1] != 0 {
            return Some(format!(
                "{} mod {} = {}.",
                ns[0],
                ns[1],
                ns[0].rem_euclid(ns[1])
            ));
        }
        return None;
    }
    // Binary -> decimal.
    if has(toks, "binary") && has(toks, "decimal") {
        if let Some(t) = toks
            .iter()
            .find(|t| t.len() >= 2 && t.chars().all(|c| c == '0' || c == '1'))
        {
            if let Ok(v) = i64::from_str_radix(t.as_str(), 2) {
                return Some(format!("{} in binary = {} in decimal.", t, v));
            }
        }
        return None;
    }
    // Hexadecimal -> decimal.
    if (has(toks, "hex") || has(toks, "hexadecimal")) && has(toks, "decimal") {
        if let Some(t) = toks.iter().find(|t| {
            t.len() >= 2
                && t.chars().all(|c| c.is_ascii_hexdigit())
                && t.chars().any(|c| c.is_ascii_alphabetic())
        }) {
            if let Ok(v) = i64::from_str_radix(t.as_str(), 16) {
                return Some(format!(
                    "{} in hexadecimal = {} in decimal.",
                    t.to_uppercase(),
                    v
                ));
            }
        }
        return None;
    }
    // Decimal -> binary / octal / hex.
    if has(toks, "binary") || has(toks, "hex") || has(toks, "hexadecimal") || has(toks, "octal") {
        if let Some(n) = int_numbers(toks).into_iter().next() {
            if n >= 0 {
                if has(toks, "binary") {
                    return Some(format!("{} in binary = {:b}.", n, n));
                }
                if has(toks, "octal") && !has(toks, "hex") && !has(toks, "hexadecimal") {
                    return Some(format!("{} in octal = {:o}.", n, n));
                }
                return Some(format!("{} in hexadecimal = {:x}.", n, n));
            }
        }
    }
    None
}

pub fn answer_word_problems(lower: &str, raw: &str) -> Option<String> {
    let toks = tokens(lower);
    if toks.is_empty() {
        return None;
    }
    if let Some(a) = date_math_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = conversion_value_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = base_mod_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = trig_answer(lower, &toks) {
        return Some(a);
    }
    if let Some(a) = log_power_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = number_theory_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = statistics_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = combinatorics_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = geometry_answer(&toks, raw) {
        return Some(a);
    }
    if let Some(a) = physics_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = chemistry_answer(&toks, raw) {
        return Some(a);
    }
    if let Some(a) = genetics_answer(lower, raw) {
        return Some(a);
    }
    if let Some(a) = finance_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = series_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = algebra_answer(&toks, raw) {
        return Some(a);
    }
    if let Some(a) = motion_answer(&toks) {
        return Some(a);
    }
    if let Some(a) = work_answer(&toks) {
        return Some(a);
    }
    None
}

// ---------------------------------------------------------------------------
// Entry point 2: catch-all worded arithmetic evaluator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum ETok {
    Num(f64),
    Plus,
    Minus,
    Times,
    Div,
    Squared,
    Cubed,
    Factorial,
    Sqrt,
    Cbrt,
    LParen,
    RParen,
}

struct ExprParser {
    toks: Vec<ETok>,
    pos: usize,
    saw_op: bool,
}

impl ExprParser {
    fn peek(&self) -> Option<&ETok> {
        self.toks.get(self.pos)
    }
    fn next(&mut self) -> Option<ETok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn parse_expr(&mut self) -> Option<f64> {
        let mut v = self.parse_term()?;
        loop {
            match self.peek() {
                Some(ETok::Plus) => {
                    self.next();
                    self.saw_op = true;
                    v += self.parse_term()?;
                }
                Some(ETok::Minus) => {
                    self.next();
                    self.saw_op = true;
                    v -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Some(v)
    }
    fn parse_term(&mut self) -> Option<f64> {
        let mut v = self.parse_factor()?;
        loop {
            match self.peek() {
                Some(ETok::Times) => {
                    self.next();
                    self.saw_op = true;
                    v *= self.parse_factor()?;
                }
                Some(ETok::Div) => {
                    self.next();
                    self.saw_op = true;
                    let d = self.parse_factor()?;
                    if d == 0.0 {
                        return None;
                    }
                    v /= d;
                }
                _ => break,
            }
        }
        Some(v)
    }
    fn parse_factor(&mut self) -> Option<f64> {
        // Prefix functions.
        match self.peek() {
            Some(ETok::Sqrt) => {
                self.next();
                self.saw_op = true;
                let v = self.parse_factor()?;
                if v < 0.0 {
                    return None;
                }
                return Some(v.sqrt());
            }
            Some(ETok::Cbrt) => {
                self.next();
                self.saw_op = true;
                let v = self.parse_factor()?;
                return Some(v.cbrt());
            }
            _ => {}
        }
        let mut v = match self.next()? {
            ETok::Num(n) => n,
            ETok::LParen => {
                let v = self.parse_expr()?;
                match self.next() {
                    Some(ETok::RParen) => v,
                    _ => return None,
                }
            }
            ETok::Minus => {
                self.saw_op = true;
                -self.parse_factor()?
            }
            _ => return None,
        };
        // Postfix: squared / cubed / factorial.
        loop {
            match self.peek() {
                Some(ETok::Squared) => {
                    self.next();
                    self.saw_op = true;
                    v *= v;
                }
                Some(ETok::Cubed) => {
                    self.next();
                    self.saw_op = true;
                    v = v.powi(3);
                }
                Some(ETok::Factorial) => {
                    self.next();
                    self.saw_op = true;
                    let n = as_int(v).filter(|x| (0..=170).contains(x))?;
                    let mut acc = 1.0f64;
                    let mut k = 2;
                    while k <= n {
                        acc *= k as f64;
                        k += 1;
                    }
                    v = acc;
                }
                _ => break,
            }
        }
        Some(v)
    }
}

fn lex_expr(toks: &[String]) -> Option<Vec<ETok>> {
    let mut out: Vec<ETok> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].as_str();
        match t {
            "please" | "equals" | "equal" | "is" => {
                i += 1;
            }
            "of" => {
                // "three quarters of 100" — 'of' as multiplication.
                out.push(ETok::Times);
                i += 1;
            }
            "and" => {
                // "and" between operands reads as addition
                // (inside number words it is already consumed).
                if matches!(
                    out.last(),
                    Some(ETok::Num(_))
                        | Some(ETok::RParen)
                        | Some(ETok::Squared)
                        | Some(ETok::Cubed)
                        | Some(ETok::Factorial)
                ) {
                    out.push(ETok::Plus);
                }
                i += 1;
            }
            "plus" | "add" => {
                out.push(ETok::Plus);
                i += 1;
            }
            "minus" | "subtract" => {
                // "minus" before a number may be a sign — only treat
                // as binary minus when an operand precedes and a
                // number-ish token follows; parse_number_at handles
                // signed numbers when lexed at that position, so
                // here: if previous token exists and next starts a
                // number, emit binary Minus.
                if !out.is_empty() {
                    out.push(ETok::Minus);
                    i += 1;
                } else if let Some((v, next)) = parse_number_at(toks, i) {
                    out.push(ETok::Num(v));
                    i = next;
                } else {
                    return None;
                }
            }
            "times" | "multiply" | "multiplied" | "x" | "*" => {
                out.push(ETok::Times);
                i += 1;
            }
            "divided" => {
                // "divided by"
                if i + 1 < toks.len() && toks[i + 1] == "by" {
                    out.push(ETok::Div);
                    i += 2;
                } else {
                    out.push(ETok::Div);
                    i += 1;
                }
            }
            "over" => {
                out.push(ETok::Div);
                i += 1;
            }
            "squared" | "square" => {
                // "square root of X" handled below via lookahead.
                if t == "square" && i + 2 < toks.len() && toks[i + 1] == "root" && toks[i + 2] == "of" {
                    out.push(ETok::Sqrt);
                    i += 3;
                } else if t == "square" && i + 1 < toks.len() && toks[i + 1] == "of" {
                    // "square of X" = X squared — approximate via
                    // sqrt twice? No: treat as postfix on following
                    // factor is wrong precedence; use Squared on
                    // previous — simplest: emit Sqrt-free approach:
                    // push Squared and let parser apply to previous
                    // factor... but nothing precedes. Handle by
                    // marking saw and letting parse_factor's prefix
                    // path treat Squared specially — not supported;
                    // fall back to None for this rare form.
                    return None;
                } else {
                    out.push(ETok::Squared);
                    i += 1;
                }
            }
            "cubed" => {
                out.push(ETok::Cubed);
                i += 1;
            }
            "cube" => {
                if i + 2 < toks.len() && toks[i + 1] == "root" && toks[i + 2] == "of" {
                    out.push(ETok::Cbrt);
                    i += 3;
                } else {
                    out.push(ETok::Cubed);
                    i += 1;
                }
            }
            "sqrt" => {
                out.push(ETok::Sqrt);
                i += 1;
            }
            "factorial" => {
                out.push(ETok::Factorial);
                i += 1;
            }
            "(" => {
                out.push(ETok::LParen);
                i += 1;
            }
            ")" => {
                out.push(ETok::RParen);
                i += 1;
            }
            _ => match parse_number_at(toks, i) {
                Some((v, next)) => {
                    out.push(ETok::Num(v));
                    i = next;
                }
                None => return None,
            },
        }
    }
    Some(out)
}

pub fn answer_word_arithmetic(lower: &str) -> Option<String> {
    // Strip leading question scaffolding.
    let mut toks = tokens(lower);
    loop {
        let first = toks.first().map(|s| s.as_str()).unwrap_or("");
        let n = match first {
            "what" => {
                if toks.get(1).map(|s| s.as_str()) == Some("is")
                    || toks.get(1).map(|s| s.as_str()) == Some("s")
                {
                    2.min(toks.len())
                } else {
                    0
                }
            }
            "calculate" | "compute" | "evaluate" | "how" => {
                // "how much is", "how many is"
                if first == "how" {
                    let mut k = 1;
                    while k < toks.len() && matches!(toks[k].as_str(), "much" | "many" | "is") {
                        k += 1;
                    }
                    k - if k > 1 { 1 } else { 0 }
                } else {
                    1
                }
            }
            _ => 0,
        };
        if n == 0 {
            break;
        }
        toks.drain(..n.min(toks.len()));
        if toks.is_empty() {
            break;
        }
    }
    if toks.is_empty() {
        return None;
    }
    let etoks = lex_expr(&toks)?;
    if etoks.is_empty() {
        return None;
    }
    // Must contain at least one operation.
    if !etoks.iter().any(|t| {
        matches!(
            t,
            ETok::Plus | ETok::Minus | ETok::Times | ETok::Div | ETok::Squared
                | ETok::Cubed | ETok::Factorial | ETok::Sqrt | ETok::Cbrt
        )
    }) {
        return None;
    }
    let mut parser = ExprParser {
        toks: etoks,
        pos: 0,
        saw_op: false,
    };
    let v = parser.parse_expr()?;
    if parser.pos != parser.toks.len() || !v.is_finite() {
        return None;
    }
    Some(fmt_num(v))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn wp(q: &str) -> Option<String> {
        answer_word_problems(&q.to_lowercase(), q)
    }
    fn wa(q: &str) -> Option<String> {
        answer_word_arithmetic(&q.to_lowercase())
    }

    #[test]
    fn conversions_with_values() {
        let a = wp("convert 5 miles to kilometres").unwrap();
        assert!(a.contains("8.04672") || a.contains("8.047"), "got: {a}");
        let a = wp("72 degrees fahrenheit in celsius").unwrap();
        assert!(a.contains("22.222"), "got: {a}");
        let a = wp("3 hours in minutes").unwrap();
        assert!(a.contains("180"), "got: {a}");
        let a = wp("convert 5 miles to hours").unwrap();
        assert!(a.contains("can't convert"), "got: {a}");
    }

    #[test]
    fn number_theory() {
        assert!(wp("is 97 prime").unwrap().contains("prime number"));
        assert!(wp("is 91 prime").unwrap().contains("7 × 13"));
        assert!(wp("what is the gcd of 48 and 36").unwrap().contains("= 12"));
        assert!(wp("what is the lcm of 4 and 6").unwrap().contains("= 12"));
        assert_eq!(wp("10 factorial").unwrap(), "10! = 3628800");
        assert!(wp("fibonacci of 10").unwrap().contains("55"));
        assert!(wp("factors of 12").unwrap().contains("1, 2, 3, 4, 6, 12"));
        assert!(wp("next prime after 100").unwrap().contains("101"));
        assert!(wp("what is the 5th prime").unwrap().contains("11"));
    }

    #[test]
    fn statistics() {
        assert!(wp("mean of 3, 5, 9, 2").unwrap().contains("4.75"));
        assert!(wp("median of 3, 5, 9, 2").unwrap().contains("4"));
        assert!(wp("mode of 1, 2, 2, 3").unwrap().contains('2'));
        assert!(wp("range of 3, 5, 9, 2").unwrap().contains('7'));
    }

    #[test]
    fn combinatorics() {
        assert!(wp("how many ways to choose 3 from 10").unwrap().contains("120"));
        assert!(wp("how many ways to arrange 3 from 10 people").unwrap().contains("720"));
        assert!(wp("probability of rolling a 6 on a die").unwrap().contains("1/6"));
        assert!(wp("probability of heads").unwrap().contains("1/2"));
    }

    #[test]
    fn geometry() {
        let a = wp("area of a circle with radius 5").unwrap();
        assert!(a.contains("78.5398"), "got: {a}");
        assert!(wp("circumference of a circle with radius 1").unwrap().contains("6.283185"));
        assert!(wp("hypotenuse of a right triangle with sides 3 and 4").unwrap().contains("= 5"));
        assert!(wp("area of a triangle with base 6 and height 4").unwrap().contains("= 12"));
        assert!(wp("volume of a cube with side 3").unwrap().contains("27"));
    }

    #[test]
    fn finance() {
        let a = wp("simple interest on 1000 at 5 percent for 3 years").unwrap();
        assert!(a.contains("150"), "got: {a}");
        let a = wp("compound interest on 1000 at 5% for 3 years").unwrap();
        assert!(a.contains("1157.625"), "got: {a}");
        let a = wp("what is 20% off 150").unwrap();
        assert!(a.contains("120"), "got: {a}");
        let a = wp("divide 100 in the ratio 2:3").unwrap();
        assert!(a.contains("40") && a.contains("60"), "got: {a}");
        let a = wp("a price rises from 80 to 100, what is the percent increase").unwrap();
        assert!(a.contains("25%"), "got: {a}");
    }

    #[test]
    fn algebra_problems() {
        let a = wp("two numbers have a sum of 20 and a product of 96, find them").unwrap();
        assert!(a.contains("8") && a.contains("12"), "got: {a}");
        let a = wp("the sum of two numbers is 20 and their difference is 6, find them").unwrap();
        assert!(a.contains("13") && a.contains("7"), "got: {a}");
        let a = wp("tom is 3 times as old as sam. in 10 years, tom will be 2 times as old as sam. how old are they")
            .unwrap();
        assert!(a.contains("30") && a.contains("10"), "got: {a}");
    }

    #[test]
    fn motion_and_work() {
        let a = wp("a car travels at 60 km/h for 2.5 hours, how far does it go").unwrap();
        assert!(a.contains("150"), "got: {a}");
        let a = wp("anna can do a job in 6 hours and ben can do it in 3 hours. how long do they take together")
            .unwrap();
        assert!(a.contains("2 hours"), "got: {a}");
        let a = wp("two cars start 300 km apart, one at 60 km/h and the other at 40 km/h, when do they meet")
            .unwrap();
        assert!(a.contains("3 hours"), "got: {a}");
    }

    #[test]
    fn date_math() {
        let a = wp("what day of the week was 2026-12-25").unwrap();
        assert!(a.contains("Friday"), "got: {a}");
        let a = wp("how many days between 2024-01-01 and 2025-01-01").unwrap();
        assert!(a.contains("366"), "got: {a}");
        let a = wp("what weekday is 25 december 2026").unwrap();
        assert!(a.contains("Friday"), "got: {a}");
    }

    #[test]
    fn word_arithmetic_chains() {
        assert_eq!(wa("what is twelve times seven"), Some("84".to_string()));
        assert_eq!(wa("two hundred plus fifty"), Some("250".to_string()));
        assert_eq!(wa("what is 5 squared plus 3 cubed"), Some("52".to_string()));
        assert_eq!(wa("square root of 144 plus 1"), Some("13".to_string()));
        assert_eq!(wa("three quarters of 100 divided by 25"), Some("3".to_string()));
        assert!(wa("what time is it").is_none());
        assert!(wa("who wrote hamlet").is_none());
    }

    #[test]
    fn plain_math_not_captured() {
        assert!(wp("what is the derivative of x^3").is_none());
        assert!(wp("integrate sin(x) dx").is_none());
        assert!(wp("what time is it").is_none());
    }
}
