use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::sync::Arc;
use std::time::Duration;
use chronos_core::{Interner, ExprBuilder, ExprId, SymbolId, symbol};
use chronos_parser::{parse_auto, parse_latex};
use chronos_simplify::Simplifier;
use chronos_calculus::{differentiate, integrate, taylor_series, IntegralResult};
use chronos_polynomial::{expr_to_poly, groebner_basis, TermOrder};
use walkdir::WalkDir;
use serde::Deserialize;

#[derive(Deserialize)]
struct BenchProblem {
    id: String,
    category: String,
    problem: String,
    expected: Option<String>,
    metadata: Option<serde_json::Value>,
}

fn load_problems(path: &str) -> Vec<BenchProblem> {
    let mut problems = Vec::new();
    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if entry.path().extension().map_or(false, |ext| ext == "jsonl") {
            let content = std::fs::read_to_string(entry.path()).unwrap_or_default();
            for line in content.lines() {
                if let Ok(p) = serde_json::from_str::<BenchProblem>(line) {
                    problems.push(p);
                }
            }
        }
    }
    problems
}

fn bench_parse(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() {
        eprintln!("No benchmark problems found, using built-in");
        return;
    }

    let mut group = c.benchmark_group("parse");
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(100);

    for problem in &problems {
        group.bench_with_input(BenchmarkId::new("auto", &problem.id), &problem.problem, |b, input| {
            let mut interner = Interner::new();
            b.iter(|| {
                let _ = parse_auto(&mut interner, black_box(input));
            });
        });
    }
    group.finish();
}

fn bench_parse_latex(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("parse_latex");
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(100);

    for problem in &problems {
        if problem.problem.contains('\\') || problem.problem.contains('^') || problem.problem.contains('_') {
            group.bench_with_input(BenchmarkId::new("latex", &problem.id), &problem.problem, |b, input| {
                let mut interner = Interner::new();
                b.iter(|| {
                    let _ = parse_latex(&mut interner, black_box(input));
                });
            });
        }
    }
    group.finish();
}

fn bench_simplify(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("simplify");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for problem in &problems {
        let mut interner = Interner::new();
        if let Ok(expr_id) = parse_auto(&mut interner, &problem.problem) {
            let interner_arc = Arc::new(interner);
            group.bench_with_input(BenchmarkId::new("simplify", &problem.id), &expr_id, |b, &expr_id| {
                let interner_clone = Arc::clone(&interner_arc);
                b.iter(|| {
                    let mut simplifier = Simplifier::new(interner_clone.clone());
                    let _ = simplifier.simplify(black_box(expr_id));
                });
            });
        }
    }
    group.finish();
}

fn bench_differentiate(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("differentiate");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for problem in &problems {
        let mut interner = Interner::new();
        if let Ok(expr_id) = parse_auto(&mut interner, &problem.problem) {
            let var = SymbolId::new(symbol::intern("x"));
            group.bench_with_input(BenchmarkId::new("diff", &problem.id), &expr_id, |b, &expr_id| {
                let mut interner_clone = interner.clone();
                b.iter(|| {
                    let _ = differentiate(&mut interner_clone, black_box(expr_id), var);
                });
            });
        }
    }
    group.finish();
}

fn bench_integrate(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("integrate");
    group.measurement_time(Duration::from_secs(20));
    group.sample_size(30);

    for problem in &problems {
        let mut interner = Interner::new();
        if let Ok(expr_id) = parse_auto(&mut interner, &problem.problem) {
            let var = SymbolId::new(symbol::intern("x"));
            group.bench_with_input(BenchmarkId::new("integrate", &problem.id), &expr_id, |b, &expr_id| {
                let mut interner_clone = interner.clone();
                b.iter(|| {
                    let _ = integrate(&mut interner_clone, black_box(expr_id), var);
                });
            });
        }
    }
    group.finish();
}

fn bench_series(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("series");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for problem in &problems {
        let mut interner = Interner::new();
        if let Ok(expr_id) = parse_auto(&mut interner, &problem.problem) {
            let var = SymbolId::new(symbol::intern("x"));
            let center = ExprId::new(symbol::intern("0"));
            group.bench_with_input(BenchmarkId::new("taylor", &problem.id), &expr_id, |b, &expr_id| {
                let mut interner_clone = interner.clone();
                b.iter(|| {
                    let _ = taylor_series(&mut interner_clone, black_box(expr_id), var, center, 6);
                });
            });
        }
    }
    group.finish();
}

fn bench_groebner(c: &mut Criterion) {
    let test_cases = vec![
        ("linear_2var", vec!["x + y - 1", "2*x - y - 1"], vec!["x", "y"]),
        ("circle_line", vec!["x^2 + y^2 - 1", "x + y - 1"], vec!["x", "y"]),
        ("quadratic_2var", vec!["x^2 + y - 1", "x + y^2 - 1"], vec!["x", "y"]),
        ("linear_3var", vec!["x + y + z - 1", "2*x - y + z - 2", "x + 2*y - z - 3"], vec!["x", "y", "z"]),
    ];

    let mut group = c.benchmark_group("groebner");
    group.measurement_time(Duration::from_secs(30));
    group.sample_size(20);

    for (name, exprs_str, vars_str) in test_cases {
        let mut interner = Interner::new();
        let exprs: Vec<ExprId> = exprs_str.iter()
            .filter_map(|s| parse_auto(&mut interner, s).ok())
            .collect();
        let vars: Vec<SymbolId> = vars_str.iter()
            .map(|s| SymbolId::new(symbol::intern(s)))
            .collect();

        if exprs.len() == exprs_str.len() {
            group.bench_with_input(BenchmarkId::new("groebner", name), &exprs, |b, exprs| {
                let mut interner_clone = interner.clone();
                b.iter(|| {
                    let _ = groebner_basis(&mut interner_clone, black_box(exprs), &vars, TermOrder::GradedRevLex);
                });
            });
        }
    }
    group.finish();
}

fn bench_polynomial_conversion(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("poly_conversion");
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(100);

    for problem in &problems {
        let mut interner = Interner::new();
        if let Ok(expr_id) = parse_auto(&mut interner, &problem.problem) {
            group.bench_with_input(BenchmarkId::new("to_poly", &problem.id), &expr_id, |b, &expr_id| {
                let mut interner_clone = interner.clone();
                b.iter(|| {
                    let _ = expr_to_poly(&mut interner_clone, black_box(expr_id));
                });
            });
        }
    }
    group.finish();
}

criterion_group!(
    cas_benches,
    bench_parse,
    bench_parse_latex,
    bench_simplify,
    bench_differentiate,
    bench_integrate,
    bench_series,
    bench_groebner,
    bench_polynomial_conversion
);
criterion_main!(cas_benches);