use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::sync::Arc;
use std::time::Duration;
use chronos_core::{Interner, ExprBuilder, ExprId, SymbolId, symbol};
use chronos_parser::parse_auto;
use chronos_proof::{Kernel, Proof, TacticInterpreter, ProofBuilder, parse_tactic_script};
use chronos_verify::{verify_proof, ProofChecker, CrossChecker, CrossCheckConfig, ExternalSystem};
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

fn bench_kernel_primitives(c: &mut Criterion) {
    let mut group = c.benchmark_group("kernel_primitives");
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(200);

    let mut interner = Interner::new();
    let kernel = Kernel::new(Arc::new(interner.clone()));

    group.bench_function("refl", |b| {
        let expr = parse_auto(&mut interner, "x = x").unwrap();
        b.iter(|| {
            let _ = kernel.refl(black_box(expr));
        });
    });

    group.bench_function("symm", |b| {
        let proof = kernel.refl(parse_auto(&mut interner, "x = y").unwrap());
        b.iter(|| {
            let _ = kernel.symm(black_box(proof.clone()));
        });
    });

    group.bench_function("trans", |b| {
        let p1 = kernel.refl(parse_auto(&mut interner, "x = y").unwrap());
        let p2 = kernel.refl(parse_auto(&mut interner, "y = z").unwrap());
        b.iter(|| {
            let _ = kernel.trans(black_box(p1.clone()), black_box(p2.clone()));
        });
    });

    group.bench_function("cong", |b| {
        let proof = kernel.refl(parse_auto(&mut interner, "x = y").unwrap());
        b.iter(|| {
            let _ = kernel.cong(black_box(proof.clone()), "f");
        });
    });

    group.bench_function("beta", |b| {
        let expr = parse_auto(&mut interner, "(\\x. x + 1) 5").unwrap();
        b.iter(|| {
            let _ = kernel.beta(black_box(expr));
        });
    });

    group.finish();
}

fn bench_tactic_linarith(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("tactic_linarith");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for problem in &problems {
        if problem.category == "linarith" || problem.problem.contains(">") || problem.problem.contains("<") {
            let mut interner = Interner::new();
            let kernel = Kernel::new(Arc::new(interner.clone()));
            let mut interp = TacticInterpreter::new(kernel);
            let mut builder = ProofBuilder::new(interp.kernel().clone());

            if let Ok(goal) = parse_auto(&mut builder.state.hypotheses, &problem.problem) {
                builder.goal(goal);

                group.bench_with_input(BenchmarkId::new("linarith", &problem.id), &(), |b, _| {
                    let mut builder_clone = builder.clone();
                    b.iter(|| {
                        let _ = builder_clone.tactic("linarith", vec![]);
                    });
                });
            }
        }
    }
    group.finish();
}

fn bench_tactic_ring(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("tactic_ring");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for problem in &problems {
        if problem.category == "ring" || problem.problem.contains('^') || problem.problem.contains('*') {
            let mut interner = Interner::new();
            let kernel = Kernel::new(Arc::new(interner.clone()));
            let mut interp = TacticInterpreter::new(kernel);
            let mut builder = ProofBuilder::new(interp.kernel().clone());

            if let Ok(goal) = parse_auto(&mut builder.state.hypotheses, &problem.problem) {
                builder.goal(goal);

                group.bench_with_input(BenchmarkId::new("ring", &problem.id), &(), |b, _| {
                    let mut builder_clone = builder.clone();
                    b.iter(|| {
                        let _ = builder_clone.tactic("ring", vec![]);
                    });
                });
            }
        }
    }
    group.finish();
}

fn bench_tactic_field(c: &mut Criterion) {
    let test_cases = vec![
        ("field_simple", "x / y * y = x"),
        ("field_complex", "(a + b) / c * c = a + b"),
        ("field_nested", "x / (y / z) = x * z / y"),
    ];

    let mut group = c.benchmark_group("tactic_field");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for (name, problem) in test_cases {
        let mut interner = Interner::new();
        let kernel = Kernel::new(Arc::new(interner.clone()));
        let mut interp = TacticInterpreter::new(kernel);
        let mut builder = ProofBuilder::new(interp.kernel().clone());

        if let Ok(goal) = parse_auto(&mut builder.state.hypotheses, problem) {
            builder.goal(goal);

            group.bench_with_input(BenchmarkId::new("field", name), &(), |b, _| {
                let mut builder_clone = builder.clone();
                b.iter(|| {
                    let _ = builder_clone.tactic("field", vec![]);
                });
            });
        }
    }
    group.finish();
}

fn bench_tactic_norm_num(c: &mut Criterion) {
    let test_cases = vec![
        ("norm_num_int", "2 + 3 = 5"),
        ("norm_num_frac", "1/2 + 1/3 = 5/6"),
        ("norm_num_pow", "2^10 = 1024"),
        ("norm_num_sqrt", "sqrt(4) = 2"),
        ("norm_num_complex", "(3 + 4i) * (3 - 4i) = 25"),
    ];

    let mut group = c.benchmark_group("tactic_norm_num");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for (name, problem) in test_cases {
        let mut interner = Interner::new();
        let kernel = Kernel::new(Arc::new(interner.clone()));
        let mut interp = TacticInterpreter::new(kernel);
        let mut builder = ProofBuilder::new(interp.kernel().clone());

        if let Ok(goal) = parse_auto(&mut builder.state.hypotheses, problem) {
            builder.goal(goal);

            group.bench_with_input(BenchmarkId::new("norm_num", name), &(), |b, _| {
                let mut builder_clone = builder.clone();
                b.iter(|| {
                    let _ = builder_clone.tactic("norm_num", vec![]);
                });
            });
        }
    }
    group.finish();
}

fn bench_tactic_induction(c: &mut Criterion) {
    let test_cases = vec![
        ("induction_sum", "∀ n : ℕ, sum_{i=0}^n i = n*(n+1)/2"),
        ("induction_pow", "∀ n : ℕ, 2^n > n"),
    ];

    let mut group = c.benchmark_group("tactic_induction");
    group.measurement_time(Duration::from_secs(20));
    group.sample_size(30);

    for (name, problem) in test_cases {
        let mut interner = Interner::new();
        let kernel = Kernel::new(Arc::new(interner.clone()));
        let mut interp = TacticInterpreter::new(kernel);
        let mut builder = ProofBuilder::new(interp.kernel().clone());

        if let Ok(goal) = parse_auto(&mut builder.state.hypotheses, problem) {
            builder.goal(goal);

            group.bench_with_input(BenchmarkId::new("induction", name), &(), |b, _| {
                let mut builder_clone = builder.clone();
                b.iter(|| {
                    let _ = builder_clone.tactic("induction", vec![]);
                });
            });
        }
    }
    group.finish();
}

fn bench_proof_checking(c: &mut Criterion) {
    let problems = load_problems("benches/data");
    if problems.is_empty() { return; }

    let mut group = c.benchmark_group("proof_checking");
    group.measurement_time(Duration::from_secs(15));
    group.sample_size(50);

    for problem in &problems {
        if problem.category == "proof" || problem.problem.contains("->") {
            let mut interner = Interner::new();
            let kernel = Kernel::new(Arc::new(interner.clone()));
            let mut interp = TacticInterpreter::new(kernel);
            let mut builder = ProofBuilder::new(interp.kernel().clone());

            if let Ok(goal) = parse_auto(&mut builder.state.hypotheses, &problem.problem) {
                builder.goal(goal);
                let _ = builder.tactic("linarith", vec![]);

                if let Ok(proof) = builder.done() {
                    let checker = ProofChecker::new(kernel.clone());

                    group.bench_with_input(BenchmarkId::new("verify", &problem.id), &proof, |b, proof| {
                        b.iter(|| {
                            let _ = verify_proof(&checker, black_box(proof.clone()));
                        });
                    });
                }
            }
        }
    }
    group.finish();
}

fn bench_cross_check(c: &mut Criterion) {
    let test_cases = vec![
        ("cross_add", "2 + 3"),
        ("cross_mul", "5 * 7"),
        ("cross_pow", "2^10"),
        ("cross_trig", "sin(pi/2)"),
    ];

    let mut group = c.benchmark_group("cross_check");
    group.measurement_time(Duration::from_secs(20));
    group.sample_size(20);

    for (name, problem) in test_cases {
        let mut interner = Interner::new();
        let expr_id = parse_auto(&mut interner, problem).unwrap();

        let config = CrossCheckConfig {
            external_systems: vec![ExternalSystem::SymPy],
            ..Default::default()
        };
        let checker = CrossChecker::new(config);

        group.bench_with_input(BenchmarkId::new("sympy", name), &expr_id, |b, &expr_id| {
            let mut interner_clone = interner.clone();
            b.iter(|| {
                let _ = checker.check(&interner_clone, black_box(expr_id));
            });
        });
    }
    group.finish();
}

fn bench_tactic_script_parsing(c: &mut Criterion) {
    let scripts = vec![
        ("simple", "rw add_comm\nsimp"),
        ("multi", "induction n with n ih\n· simp\n· simp_all [sum_range_succ]\n  <;> ring_nf at * <;> nlinarith"),
        ("linarith_seq", "have h1 : x > 0 := by linarith\nhave h2 : y > 0 := by linarith\nlinarith"),
    ];

    let mut group = c.benchmark_group("tactic_script_parse");
    group.measurement_time(Duration::from_secs(10));
    group.sample_size(200);

    for (name, script) in scripts {
        group.bench_function(name, |b| {
            b.iter(|| {
                let _ = parse_tactic_script(black_box(script));
            });
        });
    }
    group.finish();
}

criterion_group!(
    proof_benches,
    bench_kernel_primitives,
    bench_tactic_linarith,
    bench_tactic_ring,
    bench_tactic_field,
    bench_tactic_norm_num,
    bench_tactic_induction,
    bench_proof_checking,
    bench_cross_check,
    bench_tactic_script_parsing
);
criterion_main!(proof_benches);