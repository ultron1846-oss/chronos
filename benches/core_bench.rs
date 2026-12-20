// Core benchmarks for Chronos

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use chronos_core::{Interner, ExprBuilder, ExprId};
use chronos_core::symbol::intern;
use chronos_simplify::Simplifier;
use chronos_calculus::differentiate;
use std::sync::Arc;

fn bench_parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("parse");

    for expr_str in &["x + 1", "x^2 + 2*x + 1", "sin(x) + cos(x)", "\\frac{1}{2} + \\frac{1}{3}"] {
        group.bench_with_input(BenchmarkId::new("latex", expr_str), expr_str, |b, input| {
            let mut interner = Interner::new();
            b.iter(|| {
                chronos_parser::parse_latex(&mut interner, input).unwrap();
            });
        });

        group.bench_with_input(BenchmarkId::new("ascii", expr_str), expr_str, |b, input| {
            let mut interner = Interner::new();
            b.iter(|| {
                chronos_parser::parse_ascii(&mut interner, input).unwrap();
            });
        });
    }

    group.finish();
}

fn bench_interner(c: &mut Criterion) {
    let mut group = c.benchmark_group("interner");

    for size in [10, 100, 1000, 10000] {
        group.throughput(Throughput::Elements(size as u64));
        group.bench_with_input(BenchmarkId::new("insert", size), &size, |b, &size| {
            b.iter(|| {
                let mut interner = Interner::new();
                let mut builder = ExprBuilder::new(&mut interner);
                let x = intern("x");

                for i in 0..size {
                    let _ = builder.add(&[builder.int(i), builder.var(x)]);
                }
            });
        });
    }

    group.finish();
}

fn bench_simplify(c: &mut Criterion) {
    let mut group = c.benchmark_group("simplify");

    let test_cases = vec![
        ("simple", "x + 0"),
        ("constant_fold", "2 + 3"),
        ("mul_zero", "x * 0"),
        ("mul_one", "x * 1"),
        ("neg_neg", "-(-x)"),
        ("distribute", "x * (y + z)"),
        ("trig_identity", "sin(x)^2 + cos(x)^2"),
        ("log_identity", "log(x) + log(y)"),
    ];

    for (name, expr_str) in test_cases {
        group.bench_with_input(BenchmarkId::new("simplify", name), expr_str, |b, input| {
            b.iter(|| {
                let mut interner = Interner::new();
                let expr = chronos_parser::parse_ascii(&mut interner, input).unwrap();
                let mut simplifier = Simplifier::new(Arc::new(interner));
                simplifier.simplify(expr).unwrap();
            });
        });
    }

    group.finish();
}

fn bench_diff(c: &mut Criterion) {
    let mut group = c.benchmark_group("differentiate");

    let test_cases = vec![
        ("poly", "x^3 + 2*x^2 + x"),
        ("trig", "sin(x) * cos(x)"),
        ("exp", "exp(x^2)"),
        ("log", "log(x^2 + 1)"),
        ("chain", "sin(exp(x^2))"),
    ];

    for (name, expr_str) in test_cases {
        group.bench_with_input(BenchmarkId::new("diff", name), expr_str, |b, input| {
            b.iter(|| {
                let mut interner = Interner::new();
                let expr = chronos_parser::parse_ascii(&mut interner, input).unwrap();
                let x = intern("x");
                differentiate(&mut interner, expr, x);
            });
        });
    }

    group.finish();
}

fn bench_serialize(c: &mut Criterion) {
    let mut group = c.benchmark_group("serialize");

    let mut interner = Interner::new();
    let mut builder = ExprBuilder::new(&mut interner);
    let x = intern("x");
    let expr = builder.add(&[builder.int(1), builder.var(x)]);

    group.bench_function("json", |b| {
        b.iter(|| {
            let bundle = chronos_core::serialize::serialize_expr(&interner, expr);
            serde_json::to_string(&bundle).unwrap();
        });
    });

    group.bench_function("bincode", |b| {
        b.iter(|| {
            let bundle = chronos_core::serialize::serialize_expr(&interner, expr);
            bincode::encode_to_vec(&bundle, bincode::config::standard()).unwrap();
        });
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_parse,
    bench_interner,
    bench_simplify,
    bench_diff,
    bench_serialize
);
criterion_main!(benches);