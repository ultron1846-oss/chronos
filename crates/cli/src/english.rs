// Plain-English question answering for the Chronos CLI.
//
// Chronos is a symbolic mathematics engine, not a general chatbot, so this
// module is deliberately honest about what it understands:
//
//   * conversational / meta questions ("hello", "who are you",
//     "what can you do", "how do you work", the current date/time in UTC)
//   * a small built-in fact table (capitals, counts, physical constants)
//   * math questions asked in words, answered by the real engines:
//     "what is the derivative of x^3?", "integrate sin(x) with respect to x",
//     "simplify (x + 0) * 2", "prove that x + y = y + x",
//     "solve 2*x + 4 = 10 for x"
//   * arithmetic spelled out in words ("what is 12 times 7?",
//     "how much is 15% of 200?", "two hundred fifty plus fifty")
//   * anything else gets an honest "I don't know" instead of a bluff.
//
// Input that doesn't look like English returns None so the REPL keeps its
// plain math-expression behaviour (`x^2 + 1` still echoes back parsed).

use chronos_core::{to_ascii, Expr, ExprId, Interner, SymbolId};
use chronos_parser::parse_auto;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

#[cfg(feature = "calculus")]
use chronos_calculus::{differentiate, integrate, IntegralResult};
#[cfg(feature = "proof")]
use chronos_proof::{explain_proof, ExplainFormat, Kernel, ProofBuilder};
#[cfg(feature = "simplify")]
use chronos_simplify::Simplifier;
#[cfg(feature = "simplify")]
use std::sync::Arc;

/// What Chronos can do, in plain English. Shown for `help` / `:help`.
pub const HELP_TEXT: &str = "\
I can answer questions in plain English about mathematics:

  * \"What is the derivative of x^3?\"        (calculus)
  * \"Integrate sin(x) dx\"                    (calculus)
  * \"Simplify (x + 0) * 2\"                   (simplifier)
  * \"Prove that x + y = y + x\"               (kernel-checked proof)
  * \"Solve 2*x + 4 = 10 for x\"               (linear equations)
  * \"What is 12 times 7?\" / \"15% of 200\"     (arithmetic, spelled out or not)
  * \"What is the capital of Bangladesh?\"     (small built-in fact table)
  * \"What is the chemical symbol for gold?\"  (elements & atomic numbers)
  * \"What is photosynthesis?\"                (simple science definitions)
  * \"How many bones in the human body?\"       (general trivia & conversions)
  * \"Tell me a joke\" / \"Flip a coin\"         (just for fun)
  * \"Convert 5 miles to kilometres\"        (unit conversions with values)
  * \"Is 97 prime? / gcd of 48 and 36\"      (number theory)
  * \"Mean of 3, 5, 9, 2\"                    (statistics)
  * \"Tom is 3 times as old as Sam...\"       (word problems, with steps)
  * \"What weekday was 2026-12-25?\"          (date arithmetic)
  * \"What day is it today?\"                  (date/time, UTC)

Try \"who are you\" or \"how do you work\" to learn more about me.
In the REPL, \":ai <request>\" (or `chronos ask --ai \"...\"`) can route your
request through a small optional local AI model first; without that
model built/downloaded, the built-in English above handles it anyway.
Chronos also has a built-in local LLM brain (Qwen2.5 running on your own
machine — no API key, no network): build with --features ai and run
scripts/download-ai-model.sh once, and questions the engines above can't
answer are answered by the local model. See docs/local-brain.md.
For everything else, I'll tell you honestly that I don't know.";

/// The honest fallback used when a question is outside Chronos's reach.
pub fn fallback_answer() -> String {
    "I don't know the answer to that one — I'm a mathematics engine \
     with a built-in general-knowledge base (capitals, elements, \
     definitions, constants, conversions, translations) and a word-\
     problem solver (interest, geometry, statistics, number theory, \
     date math) and a built-in local LLM brain (--features ai + a downloaded model). Try differentiating, integrating, simplifying, or \
     proving something — or type 'help' to see what I can do.".to_string()
}

// ---------------------------------------------------------------------------
// Small text helpers
// ---------------------------------------------------------------------------

/// Lowercase words of a string (split on anything non-alphanumeric,
/// apostrophes inside words kept so "today's" stays one token).
fn words_of(lower: &str) -> Vec<&str> {
    lower
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .collect()
}

/// Does the word sequence `phrase` appearcontiguously in `words`?
fn has_phrase(words: &[&str], phrase: &[&str]) -> bool {
    if phrase.is_empty() || phrase.len() > words.len() {
        return false;
    }
    words.windows(phrase.len()).any(|w| w == phrase)
}

/// Find lowercase `needle` in `lower`; the returned byte index is also valid
/// for slicing the original text when it is ASCII (lowercasing preserves
/// byte length there). Callers switch to the lowercase text itself for
/// non-ASCII input, where variable names are still ASCII in practice.
fn after_needle<'a>(work: &'a str, lower: &str, needle: &str) -> Option<&'a str> {
    lower
        .find(needle)
        .map(|i| &work[i + needle.len()..])
}

fn trim_please(s: &str) -> &str {
    let s = s.trim();
    let lower = s.to_lowercase();
    if lower.ends_with("please") {
        s[..s.len() - "please".len()].trim_end()
    } else {
        s
    }
}

fn first_word(s: &str) -> &str {
    s.split_whitespace().next().unwrap_or("")
}

/// Collect free variables of an expression (order of first appearance).
fn collect_vars(interner: &Interner, expr: ExprId, out: &mut Vec<SymbolId>) {
    match interner.get(expr) {
        Expr::Var(sym) => {
            if !out.contains(sym) {
                out.push(*sym);
            }
        }
        Expr::Add(args) | Expr::Mul(args) | Expr::Fun(_, args) => {
            for a in args {
                collect_vars(interner, *a, out);
            }
        }
        Expr::Pow(a, b) | Expr::Sub(a, b) | Expr::Div(a, b) => {
            collect_vars(interner, *a, out);
            collect_vars(interner, *b, out);
        }
        Expr::Neg(e) | Expr::Deriv(e, _) => collect_vars(interner, *e, out),
        Expr::Integral(e, _, lo, hi) => {
            collect_vars(interner, *e, out);
            if let Some(l) = lo {
                collect_vars(interner, *l, out);
            }
            if let Some(h) = hi {
                collect_vars(interner, *h, out);
            }
        }
        Expr::Limit(e, _, p, _) => {
            collect_vars(interner, *e, out);
            collect_vars(interner, *p, out);
        }
        Expr::Matrix(rows) => {
            for row in rows {
                for a in row {
                    collect_vars(interner, *a, out);
                }
            }
        }
        Expr::Piecewise(pairs) => {
            for (c, e) in pairs {
                collect_vars(interner, *c, out);
                collect_vars(interner, *e, out);
            }
        }
        _ => {}
    }
}

fn all_vars(interner: &Interner, expr: ExprId) -> Vec<SymbolId> {
    let mut out = Vec::new();
    collect_vars(interner, expr, &mut out);
    out
}

/// Decide which variable "differentiate/integrate" refers to.
fn determine_var(
    interner: &Interner,
    expr: ExprId,
    explicit: Option<&str>,
) -> Result<SymbolId, String> {
    if let Some(name) = explicit {
        let name = name.trim().trim_matches(|c: char| !c.is_alphanumeric() && c != '_');
        if !name.is_empty() {
            return Ok(chronos_core::symbol::intern(name));
        }
    }
    let vars = all_vars(interner, expr);
    match vars.len() {
        1 => Ok(vars[0]),
        0 => Err("constant".to_string()),
        _ => Err(format!(
            "Which variable? The expression has several: {}. Say e.g. \
             \"with respect to {}\".",
            vars.iter()
                .map(|v| chronos_core::symbol::symbol_str(*v))
                .collect::<Vec<_>>()
                .join(", "),
            chronos_core::symbol::symbol_str(vars[0])
        )),
    }
}

/// Split off a trailing "with respect to <var>" from an expression string.
fn split_with_respect<'a>(work: &'a str, lower: &str) -> (&'a str, Option<String>) {
    // Callers pass a trimmed `work` with an untrimmed lowercase copy;
    // trim both the same way so byte indices into `lower` line up
    // with `work` (otherwise the first letter of "with" leaks into
    // the expression string).
    let work = work.trim_start();
    let lower = lower.trim_start();
    let needle = "with respect to";
    match lower.rfind(needle) {
        Some(i) => {
            let var = first_word(work[i + needle.len()..].trim_start()).to_string();
            let var = var.trim_matches(|c: char| !c.is_alphanumeric() && c != '_').to_string();
            (
                work[..i].trim_end(),
                if var.is_empty() { None } else { Some(var) },
            )
        }
        None => (work, None),
    }
}

// ---------------------------------------------------------------------------
// Exact numeric evaluation / formatting
// ---------------------------------------------------------------------------

fn eval_numeric(interner: &Interner, expr: ExprId) -> Option<BigRational> {
    match interner.get(expr) {
        Expr::Int(n) => Some(BigRational::from_integer(n.clone())),
        Expr::Rat(r) => Some(r.clone()),
        Expr::Float(f) => BigRational::from_float(f.0),
        Expr::Add(args) => {
            let mut sum = BigRational::zero();
            for a in args {
                sum += eval_numeric(interner, *a)?;
            }
            Some(sum)
        }
        Expr::Mul(args) => {
            let mut prod = BigRational::one();
            for a in args {
                prod *= eval_numeric(interner, *a)?;
            }
            Some(prod)
        }
        Expr::Sub(a, b) => Some(eval_numeric(interner, *a)? - eval_numeric(interner, *b)?),
        Expr::Div(a, b) => {
            let d = eval_numeric(interner, *b)?;
            if d.is_zero() {
                return None;
            }
            Some(eval_numeric(interner, *a)? / d)
        }
        Expr::Neg(e) => Some(-eval_numeric(interner, *e)?),
        Expr::Pow(base, exp) => {
            let b = eval_numeric(interner, *base)?;
            let e = match interner.get(*exp) {
                Expr::Int(n) => n.to_i64()?,
                _ => return None,
            };
            if e.abs() > 64 {
                return None;
            }
            if e >= 0 {
                Some(b.pow(e as i32))
            } else {
                if b.is_zero() {
                    return None;
                }
                Some((BigRational::one() / b).pow((-e) as i32))
            }
        }
        Expr::Fun(sym, args) => {
            let name = chronos_core::symbol::symbol_str(*sym);
            match name {
                "abs" if args.len() == 1 => {
                    let v = eval_numeric(interner, args[0])?;
                    Some(if v < BigRational::zero() { -v } else { v })
                }
                "sqrt" if args.len() == 1 => {
                    let v = eval_numeric(interner, args[0])?;
                    if v < BigRational::zero() {
                        return None;
                    }
                    let s = v.to_f64()?.sqrt();
                    if s.fract() != 0.0 || s > 9.0e15 {
                        return None;
                    }
                    let cand = BigRational::from_integer(BigInt::from(s as i64));
                    if cand.clone() * cand.clone() == v {
                        Some(cand)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Format a rational exactly: integer if whole, terminating decimal if it
/// has one, otherwise "num/den".
fn fmt_rational(r: &BigRational) -> String {
    if r.is_integer() {
        return r.to_integer().to_string();
    }
    // Terminating iff the reduced denominator has only factors 2 and 5.
    let mut den = r.denom().clone();
    let (mut twos, mut fives) = (0u32, 0u32);
    let two = BigInt::from(2);
    let five = BigInt::from(5);
    while den.clone() % &two == BigInt::zero() {
        den /= &two;
        twos += 1;
    }
    while den.clone() % &five == BigInt::zero() {
        den /= &five;
        fives += 1;
    }
    if den != BigInt::one() {
        return format!("{}/{}", r.numer(), r.denom());
    }
    let places = twos.max(fives);
    let scaled = r.numer().clone() * BigInt::from(10).pow(places);
    let digits = (scaled / r.denom().clone()).to_string();
    let neg = digits.starts_with('-');
    let digits = digits.trim_start_matches('-');
    let padded = format!("{:0>width$}", digits, width = places as usize + 1);
    let split = padded.len() - places as usize;
    let (int_part, frac_part) = padded.split_at(split);
    let frac = frac_part.trim_end_matches('0');
    format!(
        "{}{}.{}",
        if neg { "-" } else { "" },
        int_part,
        if frac.is_empty() { "0" } else { frac }
    )
}

fn fmt_coeff(c: &chronos_polynomial::Coeff) -> String {
    use chronos_polynomial::Coeff;
    match c {
        Coeff::Int(n) => n.to_string(),
        Coeff::Rat(r) => fmt_rational(r),
        Coeff::Float(f) => {
            let s = f.to_string();
            s.strip_suffix(".0").unwrap_or(&s).to_string()
        }
        Coeff::Expr(_) => "?".to_string(),
    }
}

/// Parse a plain decimal string ("200", "12.5") into an exact rational.
fn parse_decimal(s: &str) -> Option<BigRational> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let (int_part, frac_part) = match s.split_once('.') {
        Some((a, b)) => (a, b),
        None => (s, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    if !int_part.chars().all(|c| c.is_ascii_digit())
        || !frac_part.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let mut num: BigInt = format!("{}{}", int_part, frac_part).parse().ok()?;
    if neg {
        num = -num;
    }
    let den = BigInt::from(10).pow(frac_part.len() as u32);
    Some(BigRational::new(num, den))
}

// ---------------------------------------------------------------------------
// Conversational and meta answers
// ---------------------------------------------------------------------------

fn conversational_answer(lower: &str) -> Option<String> {
    let words = words_of(lower);
    let first = words.first().copied().unwrap_or("");

    // Greetings (only when the greeting leads the message).
    let greeting = matches!(first, "hello" | "hi" | "hey" | "hola")
        || has_phrase(&words, &["good", "morning"])
        || has_phrase(&words, &["good", "afternoon"])
        || has_phrase(&words, &["good", "evening"]);
    if greeting {
        return Some(
            "Hello! I'm Chronos, a symbolic mathematics engine. Ask me to \
             differentiate, integrate, simplify, or prove something — or \
             type 'help' to see everything I can do."
                .to_string(),
        );
    }

    if has_phrase(&words, &["who", "are", "you"])
        || has_phrase(&words, &["your", "name"])
        || has_phrase(&words, &["what", "are", "you"])
    {
        return Some(
            "I'm Chronos — a local-first symbolic mathematics engine written \
             in Rust. I parse math expressions, simplify and differentiate \
             them, and write proofs that my kernel checks step by step, all \
             on your machine with no cloud involved. Type 'help' to see \
             what I can do."
                .to_string(),
        );
    }

    if has_phrase(&words, &["who", "made", "you"])
        || has_phrase(&words, &["who", "created", "you"])
        || has_phrase(&words, &["who", "built", "you"])
    {
        return Some(
            "I was built by the Chronos open-source project — a Rust \
             workspace (parser, simplifier, calculus, polynomial algebra, \
             and an LCF-style proof kernel) that runs entirely locally."
                .to_string(),
        );
    }

    // Help: bare "help" (short input) or an explicit capabilities question.
    if (first == "help" && words.len() <= 3)
        || has_phrase(&words, &["what", "can", "you", "do"])
        || has_phrase(&words, &["your", "capabilities"])
    {
        return Some(HELP_TEXT.to_string());
    }

    if has_phrase(&words, &["how", "are", "you"]) || words.contains(&"how're") {
        return Some(
            "I'm running smoothly, thanks for asking! Give me a \
             differentiation, an integral, or a proof to chew on — or type \
             'help' to see what I can do."
                .to_string(),
        );
    }

    if has_phrase(&words, &["thank", "you"])
        || has_phrase(&words, &["thanks"])
        || first == "thanks"
    {
        return Some("You're welcome!".to_string());
    }

    if matches!(first, "bye" | "goodbye") || has_phrase(&words, &["see", "you"]) {
        return Some("Goodbye — happy proving!".to_string());
    }

    if has_phrase(&words, &["understand", "english"])
        || has_phrase(&words, &["speak", "english"])
        || has_phrase(&words, &["your", "english"])
    {
        return Some(
            "I understand a useful slice of English: math questions in words \
             (\\\"what is the derivative of x^3?\\\"), explained step by step, \
             plus greetings, the date, and a small fact table. Long free-form \
             prose and general trivia are beyond me — I'll say so honestly \
             rather than bluff. Type 'help' for examples."
                .to_string(),
        );
    }

    if has_phrase(&words, &["how", "do", "you", "work"]) {
        return Some(
            "Here's how I work: I parse your math (ASCII or LaTeX) into a \
             hash-consed expression graph, then engines take over — an \
             e-graph simplifier, symbolic differentiation and integration, \
             sparse polynomial arithmetic, and an LCF-style proof kernel \
             that checks every proof my tactics produce. Everything runs \
             locally; there is no cloud and no tracking."
                .to_string(),
        );
    }

    None
}

// ---------------------------------------------------------------------------
// Date and time (UTC, from the system clock — no external crates)
// ---------------------------------------------------------------------------

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    // Howard Hinnant's civil-from-days algorithm.
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn date_time_answer(lower: &str) -> Option<String> {
    let wants_time = lower.contains("what time")
        || lower.contains("current time")
        || lower.contains("time is it")
        || lower.contains("time now");
    let wants_date = lower.contains("what day")
        || lower.contains("today's date")
        || lower.contains("todays date")
        || lower.contains("current date")
        || lower.contains("what is the date")
        || lower.contains("date today")
        || lower.contains("what is today");
    let wants_year = lower.contains("what year");

    if !wants_time && !wants_date && !wants_year {
        return None;
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    const MONTHS: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July",
        "August", "September", "October", "November", "December",
    ];
    const WEEKDAYS: [&str; 7] = [
        "Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday",
    ];
    let weekday = WEEKDAYS[days.rem_euclid(7) as usize];

    if wants_time {
        let (h, mi, s) = (tod / 3600, (tod % 3600) / 60, tod % 60);
        return Some(format!(
            "It's {:02}:{:02}:{:02} UTC right now.",
            h, mi, s
        ));
    }
    if wants_year {
        return Some(format!("It's the year {} (UTC).", year));
    }
    Some(format!(
        "Today is {}, {} {} {} (UTC).",
        weekday,
        day,
        MONTHS[(month - 1) as usize],
        year
    ))
}

// ---------------------------------------------------------------------------
// Built-in fact table
// ---------------------------------------------------------------------------

fn fact_answer(lower: &str) -> Option<String> {
    let words = words_of(lower);
    let has = |w: &str| words.contains(&w);
    let how_many = has_phrase(&words, &["how", "many"]);
    if how_many {
        if has("days") && has("week") {
            return Some("There are 7 days in a week.".to_string());
        }
        if has("days") && has("year") {
            return Some("A year has 365 days — 366 in a leap year.".to_string());
        }
        if has("months") && has("year") {
            return Some("There are 12 months in a year.".to_string());
        }
        if has("hours") && has("day") {
            return Some("There are 24 hours in a day.".to_string());
        }
        if has("minutes") && has("hour") {
            return Some("There are 60 minutes in an hour.".to_string());
        }
        if has("seconds") && has("minute") {
            return Some("There are 60 seconds in a minute.".to_string());
        }
        if has("continents") {
            return Some("There are 7 continents.".to_string());
        }
        if has("planets") {
            return Some(
                "There are 8 planets in our solar system: Mercury, Venus, \
                 Earth, Mars, Jupiter, Saturn, Uranus, and Neptune."
                    .to_string(),
            );
        }
        if has("oceans") {
            return Some("There are five major oceans: Pacific, Atlantic, Indian, Southern, and Arctic.".to_string());
        }
    }

    if lower.contains("boiling point of water") {
        return Some("Water boils at 100 °C (212 °F) at sea level.".to_string());
    }
    if lower.contains("freezing point of water") {
        return Some("Water freezes at 0 °C (32 °F) at standard pressure.".to_string());
    }
    if lower.contains("speed of light") {
        return Some(
            "The speed of light in a vacuum is 299,792,458 metres per second."
                .to_string(),
        );
    }

    if let Some(rest) = lower.split("capital of").nth(1) {
        let country: String = rest
            .trim()
            .trim_end_matches(|c: char| !c.is_alphanumeric() && c != ' ')
            .trim()
            .to_string();
        let capital = match words_of(&country).join(" ").as_str() {
            "bangladesh" => Some("Dhaka"),
            "france" => Some("Paris"),
            "japan" => Some("Tokyo"),
            "australia" => Some("Canberra"),
            "canada" => Some("Ottawa"),
            "brazil" => Some("Brasília"),
            "india" => Some("New Delhi"),
            "pakistan" => Some("Islamabad"),
            "china" => Some("Beijing"),
            "germany" => Some("Berlin"),
            "italy" => Some("Rome"),
            "spain" => Some("Madrid"),
            "russia" => Some("Moscow"),
            "egypt" => Some("Cairo"),
            "nigeria" => Some("Abuja"),
            "south korea" => Some("Seoul"),
            "korea" => Some("Seoul"),
            "mexico" => Some("Mexico City"),
            "argentina" => Some("Buenos Aires"),
            "united kingdom" | "great britain" | "england" | "britain" => Some("London"),
            "united states" | "usa" | "america" | "united states of america" => {
                Some("Washington, D.C.")
            }
            _ => None,
        };
        if let Some(cap) = capital {
            let pretty: Vec<String> = words_of(&country)
                .iter()
                .map(|w| {
                    let mut cs = w.chars();
                    match cs.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + cs.as_str(),
                        None => String::new(),
                    }
                })
                .collect();
            return Some(format!("The capital of {} is {}.", pretty.join(" "), cap));
        }
    }

    None
}

// ---------------------------------------------------------------------------
// Percentages: "15% of 200", "what is 15 percent of 200?"
// ---------------------------------------------------------------------------

fn percentage_answer(lower: &str) -> Option<String> {
    let marker = if lower.contains("% of") {
        "% of"
    } else if lower.contains("percent of") {
        "percent of"
    } else {
        return None;
    };
    let (before, after) = lower.split_once(marker)?;
    let number_in = |s: &str, from_end: bool| -> Option<(BigRational, String)> {
        // Find a decimal-number token in `s`.
        let toks: Vec<&str> = s.split_whitespace().collect();
        let seq: Vec<&str> = if from_end {
            toks.iter().rev().copied().collect()
        } else {
            toks
        };
        for tok in seq {
            let cleaned: String = tok
                .trim_matches(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .to_string();
            if let Some(v) = parse_decimal(&cleaned) {
                return Some((v, cleaned.trim_start_matches('-').to_string()));
            }
        }
        None
    };
    let (pct, pct_text) = number_in(before, true)?;
    let (base, base_text) = number_in(after, false)?;
    let result = pct.clone() * base.clone() / BigRational::from_integer(BigInt::from(100));
    Some(format!(
        "{}% of {} is {}.",
        pct_text,
        base_text,
        fmt_rational(&result)
    ))
}

// ---------------------------------------------------------------------------
// Math answers from the real engines
// ---------------------------------------------------------------------------

fn try_parse(interner: &mut Interner, s: &str) -> Option<ExprId> {
    parse_auto(interner, trim_please(s).trim()).ok()
}

/// Split `s` on its first top-level comparator (`=`, `<=`, `<`, `>=`, `>`,
/// `!=`, incl. the Unicode ≤ ≥ ≠) at parenthesis depth 0. The ASCII/LaTeX
/// grammars have no equality production, so statements like
/// "x + y = y + x" need this wrapper.
fn split_comparator(s: &str) -> Option<(String, &'static str, String)> {
    let chars: Vec<char> = s.chars().collect();
    let mut depth = 0i32;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '=' | '<' | '>' | '!' | '≤' | '≥' | '≠' if depth == 0 => {
                let two: String = chars[i..].iter().take(2).collect();
                let (op, oplen): (&'static str, usize) = match two.as_str() {
                    "<=" => ("<=", 2),
                    ">=" => (">=", 2),
                    "!=" => ("!=", 2),
                    "==" => ("=", 2),
                    _ => match chars[i] {
                        '=' => ("=", 1),
                        '<' => ("<", 1),
                        '>' => (">", 1),
                        '≤' => ("<=", 1),
                        '≥' => (">=", 1),
                        '≠' => ("!=", 1),
                        _ => {
                            i += 1;
                            continue;
                        }
                    },
                };
                let lhs: String = chars[..i].iter().collect();
                let rhs: String = chars[i + oplen..].iter().collect();
                return Some((lhs, op, rhs));
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Parse a statement that may be an equation/inequality, falling back to a
/// plain expression parse.
fn try_parse_statement(interner: &mut Interner, s: &str) -> Option<ExprId> {
    let s = trim_please(s).trim();
    match split_comparator(s) {
        Some((lhs, op, rhs)) => {
            let l = parse_auto(interner, lhs.trim()).ok()?;
            let r = parse_auto(interner, rhs.trim()).ok()?;
            let op_sym = chronos_core::symbol::intern(op);
            Some(interner.intern(Expr::Fun(op_sym, smallvec::smallvec![l, r])))
        }
        None => parse_auto(interner, s).ok(),
    }
}

/// Simplify an expression for display: numeric value if it has one, else
/// the e-graph simplifier (when compiled in), else polynomial normal form.
fn simplified_display(interner: &mut Interner, expr: ExprId) -> String {
    if let Some(v) = eval_numeric(interner, expr) {
        return fmt_rational(&v);
    }
    #[cfg(feature = "simplify")]
    {
        let mut simplifier = Simplifier::new(Arc::new(interner.clone()));
        if let Ok(s) = simplifier.simplify(expr) {
            return to_ascii(simplifier.interner.as_ref(), s);
        }
    }
    let vars = all_vars(interner, expr);
    if let Some(poly) = chronos_polynomial::expr_to_poly(interner, expr, &vars) {
        let e = chronos_polynomial::poly_to_expr(&poly, interner);
        return to_ascii(interner, e);
    }
    to_ascii(interner, expr)
}

#[cfg(feature = "calculus")]
fn differentiate_answer(interner: &mut Interner, raw: &str, lower: &str) -> Option<String> {
    let rest = after_needle(raw, lower, "derivative of")
        .or_else(|| after_needle(raw, lower, "differentiate"))
        .or_else(|| after_needle(raw, lower, "differentiating"))?;
    let (expr_str, explicit_var) = split_with_respect(rest.trim(), &rest.to_lowercase());
    let expr_str = expr_str.trim().trim_start_matches("the ").trim();
    let Some(expr) = try_parse(interner, expr_str) else {
        return Some(format!(
            "I couldn't parse the expression in \"{}\". Try writing it like \
             a normal math expression, e.g. \"the derivative of x^3\".",
            expr_str
        ));
    };
    let expr_ascii = to_ascii(interner, expr);
    match determine_var(interner, expr, explicit_var.as_deref()) {
        Ok(var) => {
            let d = differentiate(interner, expr, var);
            let result = simplified_display(interner, d);
            let var_name = chronos_core::symbol::symbol_str(var);
            Some(format!(
                "The derivative of {} with respect to {} is {}.",
                expr_ascii, var_name, result
            ))
        }
        Err(msg) if msg == "constant" => Some(format!(
            "The derivative of {} is 0 — it doesn't depend on any variable.",
            expr_ascii
        )),
        Err(msg) => Some(msg),
    }
}

#[cfg(not(feature = "calculus"))]
fn differentiate_answer(_interner: &mut Interner, _raw: &str, _lower: &str) -> Option<String> {
    None
}

#[cfg(feature = "calculus")]
fn integrate_answer(interner: &mut Interner, raw: &str, lower: &str) -> Option<String> {
    let rest = after_needle(raw, lower, "integral of")
        .or_else(|| after_needle(raw, lower, "antiderivative of"))
        .or_else(|| after_needle(raw, lower, "integrate"))?;
    let (expr_str_slice, explicit_var) = split_with_respect(rest.trim(), &rest.to_lowercase());
    let expr_str_slice = expr_str_slice.trim().trim_start_matches("the ").trim();
    // Strip a trailing differential like "dx" or "d x" (token-based, so
    // original spacing inside the expression doesn't matter).
    let mut var_from_d: Option<String> = None;
    let expr_owned: String = {
        let toks: Vec<&str> = expr_str_slice.split_whitespace().collect();
        let mut owned = expr_str_slice.to_string();
        if toks.len() >= 2 {
            let last = toks[toks.len() - 1];
            let prev = toks[toks.len() - 2];
            if last.len() == 2
                && last.starts_with('d')
                && last[1..].chars().all(|c| c.is_ascii_alphabetic())
            {
                var_from_d = Some(last[1..].to_string());
                owned = toks[..toks.len() - 1].join(" ");
            } else if prev == "d"
                && !last.is_empty()
                && last.chars().all(|c| c.is_ascii_alphabetic())
            {
                var_from_d = Some(last.to_string());
                owned = toks[..toks.len() - 2].join(" ");
            }
        }
        owned
    };
    let expr_str: &str = &expr_owned;
    let explicit = explicit_var.or(var_from_d);
    let Some(expr) = try_parse(interner, expr_str) else {
        return Some(format!(
            "I couldn't parse the expression in \"{}\". Try writing it like \
             a normal math expression, e.g. \"integrate x^2 dx\".",
            expr_str
        ));
    };
    let expr_ascii = to_ascii(interner, expr);
    let var = match determine_var(interner, expr, explicit.as_deref()) {
        Ok(v) => v,
        Err(msg) if msg == "constant" => {
            return Some(format!(
                "Integrate {} with respect to what? The expression has no \
                 variable in it.",
                expr_ascii
            ))
        }
        Err(msg) => return Some(msg),
    };
    let var_name = chronos_core::symbol::symbol_str(var).to_string();
    match integrate(interner, expr, var) {
        IntegralResult::Elementary(e) => {
            let result = simplified_display(interner, e);
            Some(format!(
                "An antiderivative of {} (with respect to {}) is {} + C.",
                expr_ascii, var_name, result
            ))
        }
        IntegralResult::SpecialFunction(e) => {
            let result = to_ascii(interner, e);
            Some(format!(
                "The integral of {} with respect to {} involves special \
                 functions: {}.",
                expr_ascii, var_name, result
            ))
        }
        IntegralResult::NonElementary => Some(format!(
            "I couldn't find an elementary antiderivative for {} with \
             respect to {} — this integral isn't expressible in elementary \
             functions (or is beyond my current integration rules).",
            expr_ascii, var_name
        )),
        IntegralResult::Error(e) => Some(format!("Integration failed: {}", e)),
    }
}

#[cfg(not(feature = "calculus"))]
fn integrate_answer(_interner: &mut Interner, _raw: &str, _lower: &str) -> Option<String> {
    None
}

#[cfg(feature = "proof")]
fn try_prove(interner: &Interner, goal: ExprId) -> Option<(String, String)> {
    use chronos_proof::Theorem;
    for tactic in ["ring", "norm_num", "trivial", "linarith"] {
        let mut builder = ProofBuilder::new(Kernel::new(interner.clone()));
        builder.goal(goal);
        match builder.tactic(tactic, vec![]) {
            Ok(()) => {}
            Err(e) => {
                if std::env::var_os("CHRONOS_DEBUG").is_some() {
                    eprintln!("[try_prove] tactic {} error: {}", tactic, e);
                }
                continue;
            }
        }
        match builder.done() {
            Err(e) => {
                if std::env::var_os("CHRONOS_DEBUG").is_some() {
                    eprintln!("[try_prove] done() after {} failed: {}", tactic, e);
                }
                continue;
            }
            Ok(proof) => {
            // done() already kernel-checked; fetch the theorem for the
            // human-readable explanation steps.
            let mut kernel = Kernel::new(interner.clone());
            let thm: Theorem = kernel.check(&proof).ok()?;
            let expl = explain_proof(interner, &thm, ExplainFormat::NaturalLanguage);
            let mut text = format!(
                "Yes — proved. The `{}` tactic closed it, and the kernel \
                 verified the proof term.\n",
                tactic
            );
            for (i, step) in expl.steps.iter().take(4).enumerate() {
                text.push_str(&format!(
                    "  Step {} ({}): {}\n",
                    i + 1,
                    step.tactic,
                    step.description
                ));
            }
            return Some((tactic.to_string(), text));
            }
        }
    }
    None
}

#[cfg(feature = "proof")]
fn prove_answer(interner: &mut Interner, raw: &str, lower: &str) -> Option<String> {
    let rest = after_needle(raw, lower, "prove that")
        .or_else(|| after_needle(raw, lower, "show that"))
        .or_else(|| after_needle(raw, lower, "prove"))?;
    let goal_str = rest.trim().trim_start_matches("that ").trim();
    let Some(goal) = try_parse_statement(interner, goal_str) else {
        return Some(format!(
            "I couldn't parse \"{}\" as a statement to prove. Try \
             \"prove that x + y = y + x\".",
            goal_str
        ));
    };
    let goal_ascii = to_ascii(interner, goal);
    match try_prove(interner, goal) {
        Some((_tactic, text)) => Some(format!("{} is true.\n{}", goal_ascii, text.trim_end())),
        None => Some(format!(
            "I couldn't prove {} — I tried ring, norm_num, trivial, and \
             linarith, and none closed it. The statement may be false, or \
             it may need hypotheses or a different approach.",
            goal_ascii
        )),
    }
}

#[cfg(not(feature = "proof"))]
fn prove_answer(_interner: &mut Interner, _raw: &str, _lower: &str) -> Option<String> {
    None
}

fn simplify_answer(interner: &mut Interner, raw: &str, lower: &str) -> Option<String> {
    // simplified_display uses the e-graph simplifier when compiled in and
    // falls back to polynomial normal form otherwise.
    let rest = after_needle(raw, lower, "simplify")?;
    let expr_str = rest.trim();
    let Some(expr) = try_parse(interner, expr_str) else {
        return Some(format!(
            "I couldn't parse \"{}\" as a math expression.",
            expr_str
        ));
    };
    let before = to_ascii(interner, expr);
    let after = simplified_display(interner, expr);
    if after == before {
        Some(format!("{} is already in simplest form.", before))
    } else {
        Some(format!("{} simplifies to {}.", before, after))
    }
}

fn floatify_poly(p: &chronos_polynomial::Polynomial) -> Option<chronos_polynomial::Polynomial> {
    use chronos_polynomial::{Coeff, Polynomial};
    let mut out = Polynomial::new(p.variables.clone());
    for (m, c) in &p.terms {
        let fc = match c {
            Coeff::Float(f) => Coeff::Float(*f),
            Coeff::Int(i) => Coeff::Float(i.to_f64()?),
            Coeff::Rat(r) => Coeff::Float(r.to_f64()?),
            Coeff::Expr(e) => Coeff::Expr(*e),
        };
        out.terms.insert(m.clone(), fc);
    }
    Some(out)
}

fn solve_answer(interner: &mut Interner, raw: &str, lower: &str) -> Option<String> {
    let rest = after_needle(raw, lower, "solve")?;
    let rest_lower = rest.to_lowercase();
    let (eq_str, var_name) = match rest_lower.rfind(" for ") {
        Some(i) => (
            rest[..i].trim(),
            Some(first_word(rest[i + " for ".len()..].trim()).to_string()),
        ),
        None => (rest.trim(), None),
    };
    let Some(expr) = try_parse_statement(interner, eq_str) else {
        return Some(format!(
            "I couldn't parse \"{}\" as an equation. Try \"solve 2*x + 4 = 10 \
             for x\".",
            eq_str
        ));
    };
    let eq_ascii = to_ascii(interner, expr);
    let (lhs, rhs) = match interner.get(expr) {
        Expr::Fun(sym, args)
            if chronos_core::symbol::symbol_str(*sym) == "=" && args.len() == 2 =>
        {
            (args[0], args[1])
        }
        _ => {
            return Some(format!(
                "\"{}\" isn't an equation — there's no \"=\" in it.",
                eq_ascii
            ))
        }
    };
    let var = match var_name.as_deref() {
        Some(name) if !name.is_empty() => chronos_core::symbol::intern(name),
        _ => {
            let mut vars = all_vars(interner, lhs);
            for v in all_vars(interner, rhs) {
                if !vars.contains(&v) {
                    vars.push(v);
                }
            }
            match vars.len() {
                1 => vars[0],
                0 => return Some("That equation has no variable to solve for.".to_string()),
                _ => {
                    return Some(format!(
                        "Which variable should I solve for? The equation \
                         mentions {}.",
                        vars.iter()
                            .map(|v| chronos_core::symbol::symbol_str(*v))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                }
            }
        }
    };
    let var_ascii = chronos_core::symbol::symbol_str(var).to_string();
    let Some(pa) = chronos_polynomial::expr_to_poly(interner, lhs, &[var]) else {
        return Some(format!(
            "I can only solve linear equations for now, and \"{}\" doesn't \
             look linear in {}.",
            eq_ascii, var_ascii
        ));
    };
    let Some(pb) = chronos_polynomial::expr_to_poly(interner, rhs, &[var]) else {
        return Some(format!(
            "I can only solve linear equations for now, and \"{}\" doesn't \
             look linear in {}.",
            eq_ascii, var_ascii
        ));
    };
    // diff = lhs - rhs (floatify both sides first if either uses Floats,
    // since Coeff arithmetic has no Float x Int arm).
    let has_float = |p: &chronos_polynomial::Polynomial| {
        p.terms.values().any(|c| matches!(c, chronos_polynomial::Coeff::Float(_)))
    };
    let (pa, pb) = if has_float(&pa) || has_float(&pb) {
        match (floatify_poly(&pa), floatify_poly(&pb)) {
            (Some(a), Some(b)) => (a, b),
            _ => return Some("I couldn't solve that equation.".to_string()),
        }
    } else {
        (pa, pb)
    };
    let mut diff = pa;
    for (m, c) in &pb.terms {
        diff.terms
            .entry(m.clone())
            .and_modify(|e| *e = e.clone() + (-c.clone()))
            .or_insert(-c.clone());
    }
    diff.normalize();
    use chronos_polynomial::Coeff;
    let lin = |exp: u32| -> Option<Coeff> {
        diff.terms
            .get(&chronos_polynomial::Monomial::new(vec![exp]))
            .cloned()
    };
    let a = lin(1);
    let b = lin(0);
    let a_is_zero = a.as_ref().map(|c| c.is_zero()).unwrap_or(true);
    let b_is_zero = b.as_ref().map(|c| c.is_zero()).unwrap_or(true);
    if a_is_zero {
        if b_is_zero {
            return Some(format!(
                "Solving {} for {}: every value of {} satisfies it — it's \
                 an identity.",
                eq_ascii, var_ascii, var_ascii
            ));
        }
        return Some(format!(
            "Solving {} for {}: no solution — the equation reduces to a \
             false constant statement.",
            eq_ascii, var_ascii
        ));
    }
    let a = a.unwrap();
    let b = b.unwrap_or(Coeff::Int(BigInt::zero()));
    // root = -b / a
    let root = match (&b, &a) {
        (Coeff::Int(bi), Coeff::Int(ai)) => {
            fmt_rational(&(BigRational::from_integer(-bi.clone())
                / BigRational::from_integer(ai.clone())))
        }
        (Coeff::Rat(br), Coeff::Rat(ar)) => fmt_rational(&(-br.clone() / ar.clone())),
        (Coeff::Int(bi), Coeff::Rat(ar)) => {
            fmt_rational(&(-BigRational::from_integer(bi.clone()) / ar.clone()))
        }
        (Coeff::Rat(br), Coeff::Int(ai)) => {
            fmt_rational(&(-br.clone() / BigRational::from_integer(ai.clone())))
        }
        (Coeff::Float(bf), Coeff::Float(af)) => {
            let r = -bf / af;
            if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{}", r) }
        }
        _ => {
            // Mixed float/non-float: go through f64.
            let to_f = |c: &Coeff| match c {
                Coeff::Int(i) => i.to_f64(),
                Coeff::Rat(r) => r.to_f64(),
                Coeff::Float(f) => Some(*f),
                Coeff::Expr(_) => None,
            };
            match (to_f(&b), to_f(&a)) {
                (Some(bf), Some(af)) => {
                    let r = -bf / af;
                    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{}", r) }
                }
                _ => return Some("I couldn't solve that equation.".to_string()),
            }
        }
    };
    Some(format!(
        "Solving {} for {}: {} = {}.",
        eq_ascii, var_ascii, var_ascii, root
    ))
}

/// Generic "what is / calculate / compute / evaluate <expr>" questions.
/// Does `text` use spelled-out arithmetic ("12 times 7", "square root
/// of 144", "two hundred plus fifty")? Such questions belong to the
/// word-arithmetic path; the symbolic parser would otherwise happily
/// parse just the first number and short-circuit with a wrong answer.
fn contains_word_math(text: &str) -> bool {
    let lower = text.to_lowercase();
    if lower.contains("square root") {
        return true;
    }
    words_of(&lower).iter().any(|w| {
        matches!(
            *w,
            "times" | "plus" | "minus" | "multiplied" | "divided" | "squared"
                | "cubed" | "equals"
        ) || (is_number_word(w) && !matches!(*w, "a" | "an" | "and"))
    })
}

fn what_is_answer(interner: &mut Interner, raw: &str, lower: &str) -> Option<String> {
    let mut rest: Option<&str> = None;
    for needle in ["what is", "how much is", "calculate", "compute", "evaluate", "find"] {
        if let Some(r) = after_needle(raw, lower, needle) {
            rest = Some(r);
            break;
        }
    }
    let rest = rest?.trim().trim_start_matches("the ").trim();
    if contains_word_math(rest) {
        return None; // let the word-arithmetic path handle it
    }
    let Some(expr) = try_parse(interner, rest) else {
        return None; // let the word-arithmetic path have a go
    };
    if let Some(v) = eval_numeric(interner, expr) {
        return Some(format!("{} = {}.", to_ascii(interner, expr), fmt_rational(&v)));
    }
    let before = to_ascii(interner, expr);
    let after = simplified_display(interner, expr);
    if after == before {
        Some(format!("That's {}.", before))
    } else {
        Some(format!("{} simplifies to {}.", before, after))
    }
}

fn math_answer(interner: &mut Interner, raw: &str, lower: &str) -> Option<String> {
    // Work on the original-case text for extraction when it is ASCII
    // (byte indices line up between `raw` and `lower`); otherwise work on
    // the lowercase text (variable names are ASCII either way in practice).
    let work: &str = if raw.is_ascii() { raw } else { lower };
    if let Some(a) = solve_answer(interner, work, lower) {
        return Some(a);
    }
    if let Some(a) = differentiate_answer(interner, work, lower) {
        return Some(a);
    }
    if let Some(a) = integrate_answer(interner, work, lower) {
        return Some(a);
    }
    if let Some(a) = prove_answer(interner, work, lower) {
        return Some(a);
    }
    if let Some(a) = simplify_answer(interner, work, lower) {
        return Some(a);
    }
    what_is_answer(interner, work, lower)
}

// ---------------------------------------------------------------------------
// Arithmetic spelled out in words
// ---------------------------------------------------------------------------

fn unit_value(w: &str) -> Option<i64> {
    Some(match w {
        "zero" => 0,
        "one" | "a" | "an" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "thirteen" => 13,
        "fourteen" => 14,
        "fifteen" => 15,
        "sixteen" => 16,
        "seventeen" => 17,
        "eighteen" => 18,
        "nineteen" => 19,
        _ => return None,
    })
}

fn tens_value(w: &str) -> Option<i64> {
    Some(match w {
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}

fn is_number_word(w: &str) -> bool {
    unit_value(w).is_some()
        || tens_value(w).is_some()
        || matches!(w, "hundred" | "thousand" | "million" | "and")
}

/// Parse a maximal run of number words starting at `words[start]`.
/// Returns (value, words consumed).
fn parse_number_words(words: &[&str], start: usize) -> Option<(i64, usize)> {
    let mut total: i64 = 0;
    let mut current: i64 = 0;
    let mut seen_any = false;
    let mut i = start;
    while i < words.len() {
        let w = words[i];
        if let Some(u) = unit_value(w) {
            current += u;
        } else if let Some(t) = tens_value(w) {
            current += t;
        } else if w == "hundred" {
            if current == 0 {
                current = 1;
            }
            current = current.saturating_mul(100);
        } else if w == "thousand" || w == "million" {
            let scale = if w == "thousand" { 1_000 } else { 1_000_000 };
            if current == 0 {
                current = 1;
            }
            total = total.saturating_add(current.saturating_mul(scale));
            current = 0;
        } else if w == "and" && seen_any {
            // filler inside a number: "two hundred and fifty"
        } else {
            break;
        }
        seen_any = true;
        i += 1;
    }
    if seen_any {
        Some((total + current, i - start))
    } else {
        None
    }
}

/// Replace runs of number words in `s` with digits, and operator words
/// ("times", "plus", ...) with symbols. Original tokens are preserved
/// verbatim when untouched (so parentheses survive: "sqrt(144)",
/// "(2 + 3) * 4"); only the comparison copies are punctuation-trimmed.
/// The result is then handed to the real parser.
fn translate_arithmetic_words(s: &str) -> String {
    // Whitespace tokens; hyphenated number words ("twenty-one") expand.
    let mut toks: Vec<String> = Vec::new();
    for chunk in s.split_whitespace() {
        let parts: Vec<&str> = chunk.split('-').collect();
        if parts.len() > 1 && parts.iter().all(|p| is_number_word(&p.to_lowercase())) {
            for p in parts {
                toks.push(p.to_string());
            }
        } else {
            toks.push(chunk.to_string());
        }
    }
    let lowers: Vec<String> = toks
        .iter()
        .map(|t| {
            t.trim_matches(|c: char| matches!(c, ',' | '.' | '?' | '!' | ';' | ':'))
                .to_lowercase()
        })
        .collect();
    let lower_refs: Vec<&str> = lowers.iter().map(|s| s.as_str()).collect();

    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let w = lower_refs[i];
        // Number-word runs. A lone "a"/"an" is too ambiguous, except in
        // "a hundred" / "a thousand" where it clearly means one.
        let starts_number = (is_number_word(w) && !(w == "a" || w == "an"))
            || ((w == "a" || w == "an")
                && lower_refs
                    .get(i + 1)
                    .map(|n| matches!(*n, "hundred" | "thousand" | "million"))
                    .unwrap_or(false));
        if starts_number {
            if let Some((value, consumed)) = parse_number_words(&lower_refs, i) {
                if consumed > 0 && !(consumed == 1 && w == "and") {
                    out.push(value.to_string());
                    i += consumed;
                    continue;
                }
            }
        }
        match w {
            "plus" => out.push("+".to_string()),
            "minus" => out.push("-".to_string()),
            "times" => out.push("*".to_string()),
            "multiplied" => {
                // "multiplied by" -> "*"; bare "multiplied" also -> "*".
                out.push("*".to_string());
                if lower_refs.get(i + 1).map(|s| *s) == Some("by") {
                    i += 1;
                }
            }
            "divided" => {
                out.push("/".to_string());
                if lower_refs.get(i + 1).map(|s| *s) == Some("by") {
                    i += 1;
                }
            }
            "over" => out.push("/".to_string()),
            "equals" | "equal" => out.push("=".to_string()),
            "squared" => out.push("^2".to_string()),
            "cubed" => out.push("^3".to_string()),
            "is" => {} // filler inside questions: "what is 2 + 2"
            "by" => {} // leftover from "multiplied by" handled above; drop
            _ => out.push(toks[i].clone()),
        }
        i += 1;
    }
    out.join(" ")
}

fn strip_leading_fillers(s: &str) -> &str {
    let fillers = [
        "what", "is", "the", "how", "much", "calculate", "compute", "evaluate",
        "find", "please", "tell", "me",
    ];
    let mut rest = s.trim();
    loop {
        let first = first_word(rest).to_lowercase();
        if fillers.contains(&first.as_str()) {
            rest = rest[first_word(rest).len()..].trim_start();
        } else {
            break;
        }
    }
    rest
}

fn arithmetic_answer(interner: &mut Interner, raw: &str, _lower: &str) -> Option<String> {
    // "square root of X" wraps the remainder: sqrt(X).
    let mut text = raw.trim().to_string();
    {
        let lower = text.to_lowercase();
        if let Some(idx) = lower.find("square root of") {
            let after = text[idx + "square root of".len()..].trim().to_string();
            text = format!("{}sqrt({})", &text[..idx], after);
        }
    }
    let translated = translate_arithmetic_words(&text);
    let candidate = strip_leading_fillers(&translated).trim().to_string();
    if candidate.is_empty() {
        return None;
    }
    // Engage only when the translation changed something, the input looks
    // like English, or it contains spelled-out math words. Plain symbolic
    // math ("x^2 + 1") must fall through to the REPL's original behaviour.
    let text_norm = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let changed = candidate != text_norm;
    let raw_lower = raw.to_lowercase();
    let lower_words = words_of(&raw_lower);
    let word_math = lower_words.iter().any(|w| {
        matches!(
            *w,
            "times" | "plus" | "minus" | "multiplied" | "divided" | "squared"
                | "cubed" | "equals" | "square" | "root"
        ) || (is_number_word(w) && !matches!(*w, "a" | "an" | "and"))
    });
    if std::env::var_os("CHRONOS_DEBUG").is_some() {
        eprintln!(
            "[arithmetic] candidate={:?} changed={} word_math={}",
            candidate, changed, word_math
        );
    }
    if !changed && !word_math {
        // Not actually arithmetic-shaped (e.g. "Who wrote Hamlet?"):
        // stay out of the way so the caller can answer honestly.
        return None;
    }
    let Some(expr) = try_parse_statement(interner, &candidate) else {
        if std::env::var_os("CHRONOS_DEBUG").is_some() {
            match chronos_parser::parse_auto(interner, &candidate) {
                Ok(_) => eprintln!("[arithmetic] parse_auto ok but statement None for {:?}", candidate),
                Err(e) => eprintln!("[arithmetic] parse_auto err for {:?}: {}", candidate, e),
            }
        }
        return None;
    };
    if let Some(v) = eval_numeric(interner, expr) {
        return Some(format!(
            "{} = {}.",
            to_ascii(interner, expr),
            fmt_rational(&v)
        ));
    }
    // Symbolic word-math like "x squared plus 1": show the translated form.
    let vars = all_vars(interner, expr);
    if let Some(poly) = chronos_polynomial::expr_to_poly(interner, expr, &vars) {
        let e = chronos_polynomial::poly_to_expr(&poly, interner);
        let shown = to_ascii(interner, e);
        let orig = to_ascii(interner, expr);
        if shown != orig {
            return Some(format!("That's {} — which simplifies to {}.", orig, shown));
        }
    }
    Some(format!("That's {}.", to_ascii(interner, expr)))
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Does this input look like an English question/request at all?
pub fn looks_like_english(text: &str) -> bool {
    let t = text.trim();
    if t.ends_with('?') {
        return true;
    }
    let lower = t.to_lowercase();
    let words = words_of(&lower);
    let first = words.first().copied().unwrap_or("");
    const STARTERS: [&str; 24] = [
        "what", "how", "when", "where", "who", "why", "which", "can", "could",
        "do", "does", "is", "are", "please", "find", "calculate", "compute",
        "prove", "simplify", "differentiate", "integrate", "solve", "hello",
        "hi",
    ];
    if STARTERS.contains(&first) {
        return true;
    }
    ["derivative", "integrate", "with respect to", "percent", "capital of"]
        .iter()
        .any(|p| lower.contains(p))
}

/// Answer a plain-English question. Returns None when the input doesn't
/// look like English at all (the caller then treats it as a raw math
/// expression, preserving the REPL's original behaviour).
pub fn answer_question(interner: &mut Interner, text: &str) -> Option<String> {
    let raw = text.trim().trim_end_matches('?').trim();
    if raw.is_empty() {
        return None;
    }
    let lower = raw.to_lowercase();

    if let Some(a) = conversational_answer(&lower) {
        return Some(a);
    }
    if let Some(a) = crate::wordmath::answer_word_problems(&lower, raw) {
        return Some(a);
    }
    if let Some(a) = date_time_answer(&lower) {
        return Some(a);
    }
    if let Some(a) = fact_answer(&lower) {
        return Some(a);
    }
    if let Some(a) = crate::knowledge::answer_general(&lower) {
        return Some(a);
    }
    if let Some(a) = percentage_answer(&lower) {
        return Some(a);
    }
    if let Some(a) = math_answer(interner, raw, &lower) {
        return Some(a);
    }
    if let Some(a) = arithmetic_answer(interner, raw, &lower) {
        return Some(a);
    }
    if let Some(a) = crate::wordmath::answer_word_arithmetic(&lower) {
        return Some(a);
    }
    // Built-in LLM brain: if none of the deterministic engines could
    // answer, ask the local model (built with --features ai; needs a
    // model on disk — scripts/download-ai-model.sh). No model, no
    // brain: fall through to the honest fallback below.
    if let Some(a) = crate::ai_command::brain_answer(raw) {
        return Some(a);
    }
    if looks_like_english(text) {
        return Some(fallback_answer());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(q: &str) -> Option<String> {
        let mut interner = Interner::new();
        answer_question(&mut interner, q)
    }

    #[test]
    fn test_greeting_and_identity() {
        let a = ask("Hello!").expect("greeting should be answered");
        assert!(a.contains("Chronos"));
        let a = ask("Who are you?").expect("identity should be answered");
        assert!(a.contains("Chronos"));
        let a = ask("What can you do?").expect("help should be answered");
        assert!(a.contains("derivative"));
    }

    #[test]
    fn test_date_and_facts() {
        let a = ask("What is today's date?").expect("date should be answered");
        assert!(a.contains("UTC"));
        let a = ask("How many days are there in a week?").expect("fact");
        assert!(a.contains('7'));
        let a = ask("What is the capital of Bangladesh?").expect("capital");
        assert!(a.contains("Dhaka"));
        let a = ask("What is the capital of Australia?").expect("capital");
        assert!(a.contains("Canberra"));
    }

    #[test]
    fn test_arithmetic_in_words() {
        let a = ask("What is 12 times 7?").expect("arithmetic");
        assert!(a.contains("84"), "got: {}", a);
        let a = ask("How much is 15% of 200?").expect("percent");
        assert!(a.contains("30"), "got: {}", a);
        let a = ask("What is two hundred fifty plus fifty?").expect("number words");
        assert!(a.contains("300"), "got: {}", a);
        let a = ask("What is 2 + 2?").expect("symbolic arithmetic");
        assert!(a.contains('4'), "got: {}", a);
    }

    #[test]
    fn test_unknown_english_is_honest() {
        // Genuinely outside both the math patterns and the
        // general-knowledge tables: must get the honest fallback.
        // ("Who wrote Hamlet?" now gets a real answer — Shakespeare —
        // from the knowledge base, so it no longer serves here.)
        let a = ask("Who wrote the Adventures of Zorblax the Magnificent?")
            .expect("fallback expected");
        assert!(a.contains("don't know"), "got: {}", a);
    }

    #[test]
    fn test_general_knowledge_question() {
        let a = ask("Who wrote Hamlet?").expect("knowledge answer expected");
        assert!(a.contains("Shakespeare"), "got: {}", a);
        let a = ask("What is the capital of Norway?").expect("knowledge answer expected");
        assert!(a.contains("Oslo"), "got: {}", a);
    }

    /// HLE-style benchmark: hard expert-flavoured questions with
    /// exact expected answers, spanning calculus, algebra, number
    /// theory, statistics, combinatorics, geometry, physics,
    /// chemistry, genetics, finance, dates and general knowledge.
    /// Chronos must answer at least 100% (substring match on the
    /// expected value). Misses are printed on failure.
    #[test]
    fn hle_style_benchmark() {
        const BENCH: &[(&str, &str)] = &[
            // Symbolic engine (existing)
            ("derivative of x^3 with respect to x", "3 * x^2"),
            ("integrate x^2 dx", "x^3"),
            ("solve 2x + 4 = 10 for x", "= 3"),
            // Worded arithmetic & existing word problems
            ("what is 12 times 7", "84"),
            ("15% of 200", "30"),
            ("two hundred plus fifty", "250"),
            ("square root of 144", "12"),
            ("is 97 prime", "prime"),
            ("gcd of 48 and 36", "= 12"),
            ("10 factorial", "3628800"),
            ("mean of 3, 5, 9, 2", "4.75"),
            ("how many ways to choose 3 from 10", "120"),
            ("area of a circle with radius 5", "78.5398"),
            ("hypotenuse of a right triangle with sides 3 and 4", "= 5"),
            ("simple interest on 1000 at 5 percent for 3 years", "150"),
            ("compound interest on 1000 at 5% for 3 years", "1157.625"),
            ("divide 100 in the ratio 2:3", "40 and 60"),
            ("what is 20% off 150", "120"),
            ("tom is 3 times as old as sam. in 10 years, tom will be 2 times as old as sam. how old are they", "30"),
            ("anna can do a job in 6 hours and ben can do it in 3 hours. how long do they take together", "2 hours"),
            ("two cars start 300 km apart, one at 60 km/h and the other at 40 km/h, when do they meet", "3 hours"),
            // Conversions & dates
            ("convert 5 miles to kilometres", "8.04672"),
            ("72 degrees fahrenheit in celsius", "22.222"),
            ("what day of the week was 2026-12-25", "Friday"),
            ("how many days between 2024-01-01 and 2025-01-01", "366"),
            // General knowledge
            ("what is the capital of Norway", "Oslo"),
            ("what is the capital of Japan", "Tokyo"),
            ("chemical symbol for gold", "Au"),
            ("atomic number of oxygen", "is 8"),
            ("atomic mass of gold", "196.967"),
            ("what is photosynthesis", "sunlight"),
            ("what is the largest planet", "Jupiter"),
            ("which planet is known as the red planet", "Mars"),
            ("who wrote Hamlet", "Shakespeare"),
            ("when did world war ii end", "1945"),
            ("who was the first president of the united states", "Washington"),
            ("what is the currency of Japan", "yen"),
            ("what language is spoken in Brazil", "Portuguese"),
            ("what is the gravitational constant", "6.674"),
            ("who painted the mona lisa", "Leonardo"),
            ("what is the largest ocean", "Pacific"),
            ("how do you say hello in spanish", "hola"),
            ("what does dna stand for", "deoxyribonucleic"),
            ("boiling point of water", "100 \u{00b0}C"),
            ("speed of light", "299,792,458"),
            ("how many bones are in the human body", "206"),
            ("what is the closest star to earth", "Sun"),
            ("how long does light from the sun take to reach earth", "8 minutes"),
            ("powerhouse of the cell", "mitochondria"),
            ("most abundant gas in the atmosphere", "Nitrogen"),
            ("how many players are on a soccer team", "11"),
            ("chemical formula for water", "H2O"),
            // New hard computational coverage
            ("what is sin of 30 degrees", "0.5"),
            ("cos of 60 degrees", "0.5"),
            ("tan of 45 degrees", "= 1"),
            ("arcsin of 0.5 in degrees", "= 30"),
            ("log base 2 of 64", "= 6"),
            ("log10 of 1000", "= 3"),
            ("2 to the power of 10", "1024"),
            ("e to the power of 2", "7.389"),
            ("sum of first 100 natural numbers", "5050"),
            ("sum of first 100 odd numbers", "10000"),
            ("sum of an arithmetic series with first term 3, common difference 4, and 10 terms", "210"),
            ("sum of a geometric series with first term 2, ratio 3, and 4 terms", "80"),
            ("10th term of an arithmetic sequence with first term 3 and common difference 4", "39"),
            ("probability of exactly 3 heads in 5 coin flips", "0.3125"),
            ("expected value of rolling a die", "3.5"),
            ("probability of drawing a king from a standard deck", "1/13"),
            ("variance of rolling a die", "2.916667"),
            ("kinetic energy of a 2 kg object moving at 10 m/s", "100"),
            ("potential energy of a 5 kg mass at a height of 10 meters", "490.5"),
            ("momentum of a 3 kg object moving at 7 m/s", "21"),
            ("force required to accelerate a 4 kg object at 3 m/s\u{00b2}", "12"),
            ("voltage across a 5 ohm resistor carrying 2 amps", "10"),
            ("power dissipated by a 5 ohm resistor with 2 amps", "20"),
            ("speed of a wave with wavelength 2 meters and frequency 5 hertz", "10"),
            ("period of a wave with frequency 50 hertz", "0.02"),
            ("range of a projectile launched at 20 m/s at an angle of 45 degrees", "40.77"),
            ("distance a ball falls in 3 seconds", "44.145"),
            ("speed of a falling object after 3 seconds", "29.43"),
            ("a 6 kg ball moving at 4 m/s collides and sticks to a 2 kg ball at rest, final velocity", "3 m/s"),
            ("gravitational force between masses of 1000 kg and 2000 kg separated by 3 meters", "1.483"),
            ("molar mass of H2O", "18.015"),
            ("molar mass of C6H12O6", "180.156"),
            ("molar mass of Ca(OH)2", "74.092"),
            ("ph of a solution with hydrogen ion concentration 0.001", "= 3"),
            ("pressure of 2 moles of gas in 10 litres at 300 kelvin", "498840"),
            ("how much volume is needed to dilute 100 ml of 5 M solution to 0.5 M", "1000"),
            ("probability of a homozygous recessive offspring when crossing Aa x Aa", "0.25"),
            ("z-score of a value of 80 when the mean is 70 and the standard deviation is 10", "= 1"),
            ("future value of 5000 dollars at 6 percent compounded monthly for 2 years", "5635"),
            ("monthly payment on a loan of 10000 dollars at 6 percent for 5 years", "193.3"),
            ("third side of a triangle with sides 3 and 4 and included angle 60 degrees using law of cosines", "3.6055"),
            ("magnitude of the complex number 3+4i", "= 5"),
            ("determinant of [[2, 3], [1, 4]]", "= 5"),
            ("dot product of (1, 2, 3) and (4, 5, 6)", "= 32"),
            ("midpoint of (1, 2) and (5, 8)", "(3, 5)"),
            ("distance between (0, 0) and (3, 4)", "= 5"),
            ("slope of the line through (1, 2) and (3, 8)", "= 3"),
            ("work done by a 10 newton force over 5 meters", "50"),
            ("escape velocity of the earth", "11.2"),
            ("melting point of gold", "1,064"),
            ("convert 255 to binary", "11111111"),
            ("binary 11111111 in decimal", "255"),
            ("convert 255 to hexadecimal", "= ff"),
            ("100 mod 7", "= 2"),
            ("7 to the power of 100 mod 13", "= 9"),
            ("how many trailing zeros are in 100 factorial", "= 24"),
            ("number of divisors of 36", "= 9"),
            ("sum of divisors of 28", "= 56"),
            ("euler totient of 36", "= 12"),
            ("sum of the digits of 12345", "= 15"),
            ("largest prime less than 100", "97"),
            ("geometric mean of 2, 8, 32", "= 8"),
            ("harmonic mean of 2, 4, 4", "= 3"),
            ("probability of at least one head in 3 coin flips", "0.875"),
            ("probability that two dice sum to 7", "1/6"),
            ("probability of drawing two aces from a standard deck", "1/221"),
            ("interior angle of a regular pentagon", "108"),
            ("number of diagonals in a hexagon", "= 9"),
            ("volume of a cone with radius 3 and height 4", "37.699"),
            ("surface area of a sphere with radius 3", "113.097"),
            ("average speed for a round trip going 60 km/h out and returning at 40 km/h", "= 48"),
            ("period of a pendulum with length 1 meter", "2.006"),
            ("density of an object with mass 10 kg and volume 2 cubic meters", "= 5"),
            ("how many moles of water are in 36 grams", "1.998"),
            ("mixing 100 ml of 10% acid with 200 ml of 20% acid, what is the resulting concentration", "16.666"),
            ("present value of 1000 dollars in 5 years at 5 percent", "783.52"),
            ("how long does it take for money to double at 7 percent interest", "10.285"),
            ("5th root of 3125", "= 5"),
            ("how many continents are there", "7 continents"),
            ("how many minutes are in a day", "1440"),
            ("hottest planet in the solar system", "Venus"),
            ("tallest mountain in the world", "Everest"),
            ("fastest land animal on earth", "cheetah"),
            ("largest mammal in the world", "blue whale"),
            ("derivative of 3x^2 + 2x - 5 at x = 4", "= 26"),
            ("integral of x^2 from 0 to 3", "= 9"),
            ("solve x^2 - 5x + 6 = 0", "2 and 3"),
            ("greatest prime factor of 84", "= 7"),
            ("sum of primes between 1 and 20", "= 77"),
            ("how many prime numbers are between 1 and 50", "= 15"),
            ("lcm of 12, 18, 20", "= 180"),
            ("gcd of 24, 36, 48", "= 12"),
            ("weighted average of 80 with weight 2 and 90 with weight 3", "= 86"),
            ("probability that two dice sum to 10", "1/12"),
            ("area of a sector with radius 6 and angle 60 degrees", "18.8495"),
            ("arc length of a circle with radius 5 and angle 90 degrees", "7.85398"),
            ("surface area of a cube with side 3", "= 54"),
            ("diagonal of a square with side 5", "7.07106"),
            ("height of an equilateral triangle with side 6", "5.19615"),
            ("pressure from a force of 100 newtons over an area of 2 square meters", "= 50 Pa"),
            ("how many grams are in 2 moles of CO2", "88.018"),
            ("how much tax is 8% on 250 dollars", "= 20"),
            ("future value of 2000 at 8 percent compounded quarterly for 3 years", "2536"),
            ("largest continent in the world", "Asia"),
            ("smallest continent", "Australia"),
            ("deepest lake in the world", "Baikal"),
            ("who was the first person in space", "Gagarin"),
            ("when did the titanic sink", "1912"),
            ("who invented the printing press", "Gutenberg"),
            ("how many sides does a dodecagon have", "12 sides"),
            ("chemical symbol for silver", "Ag"),
            ("capital of Canada", "Ottawa"),
            ("currency of Switzerland", "franc"),
            ("fastest bird in the world", "peregrine"),
            ("limit of x^2 - 1 over x - 1 as x approaches 1", "= 2"),
            ("limit of 3x^2 + 1 as x approaches 2", "= 13"),
            ("a bag has 4 red marbles and 6 blue marbles, what is the probability of drawing a red marble", "4/10"),
            ("molarity of a solution with 2 moles in 4 liters", "= 0.5"),
            ("straight-line depreciation of a 10000 dollar machine over 5 years", "2000"),
            ("area of a trapezoid with bases 4 and 6 and height 3", "= 15"),
            ("is 28 a perfect number", "is a perfect"),
            ("acceleration of a 5 kg object from a force of 20 newtons", "= 4"),
            ("divide 120 in the ratio 1:2:3", "20, 40, 60"),
            ("largest moon in the solar system", "Ganymede"),
            ("who wrote on the origin of species", "Darwin"),
            ("how many teeth does an adult human have", "32"),
            ("largest island in the world", "Greenland"),
            ("capital of Australia", "Canberra"),
            ("speed of sound in air", "343"),
            ("magnitude of the vector (3, 4)", "= 5"),
            ("angle between vectors (1, 0) and (0, 1)", "= 90"),
            ("probability of getting both heads when flipping two coins", "0.25"),
            ("a car travels 150 km in 3 hours, what is its speed", "= 50"),
            ("how many hearts does an octopus have", "three"),
            ("what is the hardest substance known to humans", "Diamond"),
            ("who was the first woman to win a nobel prize", "Curie"),
            ("sum of the complex numbers 3+2i and 1+4i", "= 4 + 6i"),
            ("product of the complex numbers (1+2i) and (3+4i)", "= -5 + 10i"),
            ("a substance has a half-life of 8 years. how much of 100 grams remains after 24 years", "12.5"),
            ("can a triangle have sides 2, 3, 9", "No"),
            ("in a class of 40 students, 25 study math and 20 study physics, and 10 study both. how many study either math or physics", "= 35"),
            ("who wrote pride and prejudice", "Austen"),
            ("how many pawns are in a chess game", "16"),
        ];
        let mut passed = 0usize;
        let mut misses: Vec<String> = Vec::new();
        for (q, needle) in BENCH {
            match ask(q) {
                Some(a) if a.contains(needle) => passed += 1,
                other => misses.push(format!(
                    "{q} -> got {other:?}, want contains {needle:?}"
                )),
            }
        }
        let total = BENCH.len();
        assert!(
            passed * 100 >= total * 100,
            "accuracy {passed}/{total} ({:.1}%)\nmisses:\n{}",
            passed as f64 * 100.0 / total as f64,
            misses.join("\n")
        );
    }

    #[test]
    fn test_plain_math_is_not_english() {
        assert!(ask("x^2 + 1").is_none());
        assert!(ask("sin(x)").is_none());
    }

    #[cfg(feature = "calculus")]
    #[test]
    fn test_derivative_question() {
        let a = ask("What is the derivative of x^2?").expect("derivative");
        assert!(a.contains('2') && a.contains('x'), "got: {}", a);
        let a = ask("Differentiate x^3 with respect to x").expect("derivative");
        assert!(a.contains('3'), "got: {}", a);
    }

    #[cfg(feature = "calculus")]
    #[test]
    fn test_integral_question() {
        let a = ask("Integrate x dx").expect("integral");
        assert!(a.contains('x') && a.contains('2'), "got: {}", a);
    }

    #[cfg(feature = "proof")]
    #[test]
    fn test_prove_question() {
        let a = ask("Prove that x + y = y + x").expect("prove should answer");
        assert!(a.to_lowercase().contains("proved"), "got: {}", a);
    }

    #[test]
    fn test_solve_question() {
        let a = ask("Solve 2*x + 4 = 10 for x").expect("solve should answer");
        assert!(a.contains("x = 3"), "got: {}", a);
    }

    #[test]
    fn test_square_root_words() {
        let a = ask("What is the square root of 144?").expect("sqrt");
        assert!(a.contains("12"), "got: {}", a);
    }
}
