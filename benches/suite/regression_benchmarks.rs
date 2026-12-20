use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput, Measurement};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::fs;
use std::path::Path;
use chronos_core::{Interner, ExprBuilder, ExprId, SymbolId, symbol};
use chronos_parser::parse_auto;
use chronos_simplify::Simplifier;
use chronos_calculus::{differentiate, integrate, taylor_series};
use chronos_polynomial::{expr_to_poly, groebner_basis, TermOrder};
use chronos_proof::{Kernel, Proof, TacticInterpreter, ProofBuilder};
use walkdir::WalkDir;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize)]
struct BenchProblem {
    id: String,
    category: String,
    problem: String,
    expected: Option<String>,
    metadata: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct RegressionData {
    #[serde(flatten)]
    measurements: HashMap<String, Vec<f64>>,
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

fn regression_file_path() -> &'static str {
    "benches/suite/regression_data.json"
}

fn load_regression_data() -> RegressionData {
    fs::read_to_string(regression_file_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_regression_data(data: &RegressionData) {
    let _ = fs::write(regression_file_path(), serde_json::to_string_pretty(data).unwrap());
}

fn record_measurement(data: &mut RegressionData, name: &str, value: f64) {
    data.measurements.entry(name.to_string()).or_default().push(value);
    if data.measurements[name].len() > 100 {
        data.measurements.get_mut(name).unwrap().remove(0);
    }
}

fn bench_regression_parse(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut data = load_regression_data();
    let mut group = c.benchmark_group("regression_parse");
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(100);

    for problem in &problems {
        group.bench_with_input(BenchmarkId::new("parse", &problem.id), &problem.problem, |b, input| {
            let mut interner = Interner::new();
            b.iter_custom(|iters| {
                let start = Instant::now();
                for _ in 0..iters {
                    let _ = parse_auto(&mut interner, black_box(input));
                }
                start.elapsed()
            });
        });
    }
    group.finish();
}

fn bench_regression_simplify(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut data = load_regression_data();
    let mut group = c.benchmark_group("regression_simplify");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for problem in &problems {
        let mut interner = Interner::new();
        if let Ok(expr_id) = parse_auto(&mut interner, &problem.problem) {
            let interner_arc = Arc::new(interner);
            group.bench_with_input(BenchmarkId::new("simplify", &problem.id), &expr_id, |b, &expr_id| {
                let interner_clone = Arc::clone(&interner_arc);
                b.iter_custom(|iters| {
                    let start = Instant::now();
                    for _ in 0..iters {
                        let mut simplifier = Simplifier::new(interner_clone.clone());
                        let _ = simplifier.simplify(black_box(expr_id));
                    }
                    start.elapsed()
                });
            });
        }
    }
    group.finish();
}

fn bench_regression_differentiate(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut data = load_regression_data();
    let mut group = c.benchmark_group("regression_differentiate");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for problem in &problems {
        let mut interner = Interner::new();
        if let Ok(expr_id) = parse_auto(&mut interner, &problem.problem) {
            let var = SymbolId::new(symbol::intern("x"));
            group.bench_with_input(BenchmarkId::new("diff", &problem.id), &expr_id, |b, &expr_id| {
                let mut interner_clone = interner.clone();
                b.iter_custom(|iters| {
                    let start = Instant::now();
                    for _ in 0..iters {
                        let _ = differentiate(&mut interner_clone, black_box(expr_id), var);
                    }
                    start.elapsed()
                });
            });
        }
    }
    group.finish();
}

fn bench_regression_integrate(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut data = load_regression_data();
    let mut group = c.benchmark_group("regression_integrate");
    group.measurement_time(Duration::from_secs(20));
    group.sample_size(30);

    for problem in &problems {
        let mut interner = Interner::new();
        if let Ok(expr_id) = parse_auto(&mut interner, &problem.problem) {
            let var = SymbolId::new(symbol::intern("x"));
            group.bench_with_input(BenchmarkId::new("integrate", &problem.id), &expr_id, |b, &expr_id| {
                let mut interner_clone = interner.clone();
                b.iter_custom(|iters| {
                    let start = Instant::now();
                    for _ in 0..iters {
                        let _ = integrate(&mut interner_clone, black_box(expr_id), var);
                    }
                    start.elapsed()
                });
            });
        }
    }
    group.finish();
}

fn bench_regression_groebner(c: &mut Criterion) {
    let test_cases = vec![
        ("regression_linear_2var", vec!["x + y - 1", "2*x - y - 1"], vec!["x", "y"]),
        ("regression_circle_line", vec!["x^2 + y^2 - 1", "x + y - 1"], vec!["x", "y"]),
        ("regression_quadratic_2var", vec!["x^2 + y - 1", "x + y^2 - 1"], vec!["x", "y"]),
        ("regression_linear_3var", vec!["x + y + z - 1", "2*x - y + z - 2", "x + 2*y - z - 3"], vec!["x", "y", "z"]),
    ];

    let mut data = load_regression_data();
    let mut group = c.benchmark_group("regression_groebner");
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
                b.iter_custom(|iters| {
                    let start = Instant::now();
                    for _ in 0..iters {
                        let _ = groebner_basis(&mut interner_clone, black_box(exprs), &vars, TermOrder::GradedRevLex);
                    }
                    start.elapsed()
                });
            });
        }
    }
    group.finish();
}

fn bench_regression_proof(c: &mut Criterion) {
    let test_cases = vec![
        ("regression_ring", "(x + y)^2 = x^2 + 2*x*y + y^2"),
        ("regression_linarith", "x > 0 -> y > 0 -> x + y > 0"),
        ("regression_norm_num", "2 + 3 = 5"),
    ];

    let mut data = load_regression_data();
    let mut group = c.benchmark_group("regression_proof");
    group.measurement_time(Duration::from_secs(20));
    group.sample_size(30);

    for (name, problem) in test_cases {
        let mut interner = Interner::new();
        let kernel = Kernel::new(Arc::new(interner.clone()));
        let mut interp = TacticInterpreter::new(kernel.clone());
        let mut builder = ProofBuilder::new(interp.kernel().clone());

        if let Ok(goal) = parse_auto(&mut builder.state.hypotheses, problem) {
            builder.goal(goal);

            group.bench_with_input(BenchmarkId::new("proof", name), &(), |b, _| {
                let mut builder_clone = builder.clone();
                b.iter_custom(|iters| {
                    let start = Instant::now();
                    for _ in 0..iters {
                        let _ = builder_clone.tactic("ring", vec![]);
                    }
                    start.elapsed()
                });
            });
        }
    }
    group.finish();
}

fn bench_wasm_size_regression(c: &mut Criterion) {
    let mut group = c.benchmark_group("regression_wasm_size");
    group.measurement_time(Duration::from_secs(5));
    group.sample_size(10);

    group.bench_function("wasm_binary_size", |b| {
        b.iter(|| {
            let wasm_path = Path::new("../../web/pkg/chronos_cli_bg.wasm");
            if wasm_path.exists() {
                let size = fs::metadata(wasm_path).unwrap().len() as f64 / 1024.0;
                black_box(size)
            } else {
                black_box(0.0)
            }
        });
    });

    group.bench_function("js_bundle_size", |b| {
        b.iter(|| {
            let js_path = Path::new("../../web/pkg/chronos_cli.js");
            if js_path.exists() {
                let size = fs::metadata(js_path).unwrap().len() as f64 / 1024.0;
                black_box(size)
            } else {
                black_box(0.0)
            }
        });
    });

    group.finish();
}

fn bench_memory_usage(c: &mut Criterion) {
    let mut group = c.benchmark_group("regression_memory");
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(20);

    group.bench_function("interner_memory", |b| {
        b.iter(|| {
            let mut interner = Interner::new();
            for i in 0..10000 {
                let _ = parse_auto(&mut interner, &format!("x + {}", i));
            }
            let size = std::mem::size_of_val(&interner) as f64 / 1024.0;
            black_box(size)
        });
    });

    group.bench_function("e_graph_memory", |b| {
        b.iter(|| {
            let mut interner = Interner::new();
            let expr = parse_auto(&mut interner, "(x + 1)^10").unwrap();
            let mut simplifier = Simplifier::new(Arc::new(interner));
            let _ = simplifier.simplify(expr);
            black_box(0.0)
        });
    });

    group.finish();
}

fn bench_startup_time(c: &mut Criterion) {
    let mut group = c.benchmark_group("regression_startup");
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(50);

    group.bench_function("engine_init", |b| {
        b.iter(|| {
            let mut interner = Interner::new();
            let _ = parse_auto(&mut interner, "x + 1");
            black_box(interner)
        });
    });

    group.bench_function("kernel_init", |b| {
        b.iter(|| {
            let interner = Interner::new();
            let _ = Kernel::new(Arc::new(interner));
        });
    });

    group.finish();
}

criterion_group!(
    regression_benches,
    bench_regression_parse,
    bench_regression_simplify,
    bench_regression_differentiate,
    bench_regression_integrate,
    bench_regression_groebner,
    bench_regression_proof,
    bench_wasm_size_regression,
    bench_memory_usage,
    bench_startup_time
);
criterion_main!(regression_benches);