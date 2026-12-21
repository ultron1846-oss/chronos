// Step-by-step proof explanation generator

use super::kernel::{Theorem, Proof};
use chronos_core::{Expr, ExprId, Interner, SymbolId};
use std::collections::HashMap;

/// Explanation format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExplainFormat {
    NaturalLanguage,
    Latex,
    Markdown,
    Html,
}

/// Explanation step
#[derive(Debug, Clone)]
pub struct ExplanationStep {
    pub step_number: usize,
    pub tactic: String,
    pub description: String,
    pub before: Option<ExprId>,
    pub after: Option<ExprId>,
    pub justification: String,
}

/// Generated explanation
#[derive(Debug, Clone)]
pub struct Explanation {
    pub theorem_name: String,
    pub statement: String,
    pub steps: Vec<ExplanationStep>,
    pub conclusion: String,
}

/// Explain a proof step by step
pub fn explain_proof(
    interner: &Interner,
    theorem: &Theorem,
    format: ExplainFormat,
) -> Explanation {
    let mut steps = Vec::new();
    let mut step_num = 0;

    // Extract steps from proof
    extract_proof_steps(interner, &theorem.proof, &mut steps, &mut step_num);

    let statement = chronos_core::to_latex(interner, theorem.statement);
    let conclusion = format!("Therefore, {} is proved.", theorem.name);

    Explanation {
        theorem_name: theorem.name.clone(),
        statement,
        steps,
        conclusion,
    }
}

fn extract_proof_steps(
    interner: &Interner,
    proof: &Proof,
    steps: &mut Vec<ExplanationStep>,
    step_num: &mut usize,
) {
    *step_num += 1;
    let step = match proof {
        Proof::Refl(e) => ExplanationStep {
            step_number: *step_num,
            tactic: "refl".to_string(),
            description: format!("Reflexivity: {} = {}",
                chronos_core::to_ascii(interner, *e),
                chronos_core::to_ascii(interner, *e)),
            before: Some(*e),
            after: Some(*e),
            justification: "Everything is equal to itself".to_string(),
        },
        Proof::Symm(p) => {
            extract_proof_steps(interner, p, steps, step_num);
            let prev = steps.last().cloned();
            ExplanationStep {
                step_number: *step_num,
                tactic: "symm".to_string(),
                description: "Apply symmetry of equality".to_string(),
                before: prev.as_ref().and_then(|s| s.after),
                after: prev.as_ref().and_then(|s| s.before),
                justification: "If a = b then b = a".to_string(),
            }
        }
        Proof::Trans(p1, p2) => {
            extract_proof_steps(interner, p1, steps, step_num);
            let mid_step = *step_num;
            extract_proof_steps(interner, p2, steps, step_num);
            ExplanationStep {
                step_number: *step_num,
                tactic: "trans".to_string(),
                description: "Combine equalities by transitivity".to_string(),
                before: None,
                after: None,
                justification: "If a = b and b = c then a = c".to_string(),
            }
        }
        Proof::Cong(f, args) => {
            for arg in args {
                extract_proof_steps(interner, arg, steps, step_num);
            }
            ExplanationStep {
                step_number: *step_num,
                tactic: "cong".to_string(),
                description: format!("Apply congruence for function {}",
                    chronos_core::symbol::symbol_str(*f)),
                before: None,
                after: None,
                justification: "If arguments are equal, function applications are equal".to_string(),
            }
        }
        Proof::Rewrite(eq, from, to) => {
            extract_proof_steps(interner, eq, steps, step_num);
            ExplanationStep {
                step_number: *step_num,
                tactic: "rw".to_string(),
                description: format!("Rewrite using {} = {}",
                    chronos_core::to_ascii(interner, *from),
                    chronos_core::to_ascii(interner, *to)),
                before: Some(*from),
                after: Some(*to),
                justification: "Substitute equals for equals".to_string(),
            }
        }
        Proof::Simp(e) => ExplanationStep {
            step_number: *step_num,
            tactic: "simp".to_string(),
            description: format!("Simplify {}", chronos_core::to_ascii(interner, *e)),
            before: Some(*e),
            after: Some(*e),
            justification: "Simplification by computation and rewriting".to_string(),
        },
        Proof::Trivial => ExplanationStep {
            step_number: *step_num,
            tactic: "trivial".to_string(),
            description: "Goal is trivially true".to_string(),
            before: None,
            after: None,
            justification: "No further proof needed".to_string(),
        },
        Proof::Assume(e) => ExplanationStep {
            step_number: *step_num,
            tactic: "assume".to_string(),
            description: format!("Assume {}", chronos_core::to_ascii(interner, *e)),
            before: None,
            after: Some(*e),
            justification: "Assumption introduced".to_string(),
        },
        Proof::Mp(p1, p2) => {
            extract_proof_steps(interner, p1, steps, step_num);
            extract_proof_steps(interner, p2, steps, step_num);
            ExplanationStep {
                step_number: *step_num,
                tactic: "mp".to_string(),
                description: "Apply modus ponens".to_string(),
                before: None,
                after: None,
                justification: "If P and P → Q then Q".to_string(),
            }
        }
        Proof::ForallIntro(var, p) => {
            extract_proof_steps(interner, p, steps, step_num);
            ExplanationStep {
                step_number: *step_num,
                tactic: "forall_intro".to_string(),
                description: format!("Generalize over {}", chronos_core::symbol::symbol_str(*var)),
                before: None,
                after: None,
                justification: "Universal generalization".to_string(),
            }
        }
        Proof::ExistsIntro(witness, _prop) => {
            // prop is an ExprId (the proposition), not a Proof, so we can't extract steps
            ExplanationStep {
                step_number: *step_num,
                tactic: "exists_intro".to_string(),
                description: format!("Provide witness {}", chronos_core::to_ascii(interner, *witness)),
                before: None,
                after: None,
                justification: "Existential introduction".to_string(),
            }
        }
        Proof::Induction { prop, base, step } => {
            extract_proof_steps(interner, base, steps, step_num);
            let base_step = *step_num;
            extract_proof_steps(interner, step, steps, step_num);
            ExplanationStep {
                step_number: *step_num,
                tactic: "induction".to_string(),
                description: "Apply mathematical induction".to_string(),
                before: None,
                after: Some(prop.clone()),
                justification: "Base case and inductive step proved".to_string(),
            }
        }
        Proof::Cases { expr, cases } => {
            for (pat, pf) in cases {
                extract_proof_steps(interner, pf, steps, step_num);
            }
            ExplanationStep {
                step_number: *step_num,
                tactic: "cases".to_string(),
                description: format!("Case analysis on {}", chronos_core::to_ascii(interner, *expr)),
                before: None,
                after: None,
                justification: "Exhaustive case analysis".to_string(),
            }
        }
        Proof::Beta(fn_expr, arg) => ExplanationStep {
            step_number: *step_num,
            tactic: "beta".to_string(),
            description: "Beta reduction".to_string(),
            before: Some(*fn_expr),
            after: Some(*arg),
            justification: "(λx. t) u = t[u/x]".to_string(),
        },
        Proof::ForallElim(p, e) => {
            extract_proof_steps(interner, p, steps, step_num);
            ExplanationStep {
                step_number: *step_num,
                tactic: "forall_elim".to_string(),
                description: "Instantiate universal quantifier".to_string(),
                before: None,
                after: Some(*e),
                justification: "If ∀x. P(x) then P(e)".to_string(),
            }
        }
        Proof::ExistsElim(p, var, body) => {
            extract_proof_steps(interner, p, steps, step_num);
            extract_proof_steps(interner, body, steps, step_num);
            ExplanationStep {
                step_number: *step_num,
                tactic: "exists_elim".to_string(),
                description: format!("Eliminate existential using {}", chronos_core::symbol::symbol_str(*var)),
                before: None,
                after: None,
                justification: "If ∃x. P(x) and P(x) → Q then Q".to_string(),
            }
        }
        Proof::Subst(eq, from, to, body) => {
            extract_proof_steps(interner, eq, steps, step_num);
            extract_proof_steps(interner, body, steps, step_num);
            ExplanationStep {
                step_number: *step_num,
                tactic: "subst".to_string(),
                description: format!(
                    "Substitute equals for equals: rewrite by {} = {}",
                    chronos_core::to_ascii(interner, *from),
                    chronos_core::to_ascii(interner, *to)
                ),
                before: Some(*to),
                after: Some(*from),
                justification: "If from = to, a proposition about to may be rewritten as a proposition about from".to_string(),
            }
        }
        Proof::Apply { .. } => ExplanationStep {
            step_number: *step_num,
            tactic: "apply".to_string(),
            description: "Apply lemma".to_string(),
            before: None,
            after: None,
            justification: "Apply a previously proven lemma".to_string(),
        }
    };
    steps.push(step);
}

/// Render explanation in the specified format
pub fn render_explanation(explanation: &Explanation, format: ExplainFormat) -> String {
    match format {
        ExplainFormat::NaturalLanguage => render_natural(explanation),
        ExplainFormat::Latex => render_latex(explanation),
        ExplainFormat::Markdown => render_markdown(explanation),
        ExplainFormat::Html => render_html(explanation),
    }
}

fn render_natural(explanation: &Explanation) -> String {
    let mut out = String::new();
    out.push_str(&format!("Proof of {}\n", explanation.theorem_name));
    out.push_str(&format!("Statement: {}\n\n", explanation.statement));

    for step in &explanation.steps {
        out.push_str(&format!("Step {}: {}\n", step.step_number, step.description));
        out.push_str(&format!("  Justification: {}\n", step.justification));
        if let Some(before) = step.before {
            out.push_str(&format!("  Before: {}\n", before));
        }
        if let Some(after) = step.after {
            out.push_str(&format!("  After: {}\n", after));
        }
        out.push('\n');
    }

    out.push_str(&explanation.conclusion);
    out
}

fn render_latex(explanation: &Explanation) -> String {
    let mut out = String::new();
    out.push_str(&format!("\\section{{Proof of {}}}\n", explanation.theorem_name));
    out.push_str(&format!("\\textbf{{Statement:}} ${}$\n\n", explanation.statement));

    for step in &explanation.steps {
        out.push_str(&format!("\\paragraph{{Step {}: {}}}\n", step.step_number, step.tactic));
        out.push_str(&format!("{}\n\n", step.description));
        if let Some(before) = step.before {
            out.push_str(&format!("Before: ${}$\n", before));
        }
        if let Some(after) = step.after {
            out.push_str(&format!("After: ${}$\n", after));
        }
        out.push_str(&format!("\\textit{{Justification:}} {}\n\n", step.justification));
    }

    out.push_str(&format!("\\textbf{{Conclusion:}} {}\n", explanation.conclusion));
    out
}

fn render_markdown(explanation: &Explanation) -> String {
    let mut out = String::new();
    out.push_str(&format!("# Proof of {}\n\n", explanation.theorem_name));
    out.push_str(&format!("**Statement:** `{}`\n\n", explanation.statement));

    for step in &explanation.steps {
        out.push_str(&format!("## Step {}: {}\n\n", step.step_number, step.tactic));
        out.push_str(&format!("{}\n\n", step.description));
        if let Some(before) = step.before {
            out.push_str(&format!("**Before:** `{}`\n\n", before));
        }
        if let Some(after) = step.after {
            out.push_str(&format!("**After:** `{}`\n\n", after));
        }
        out.push_str(&format!("*Justification:* {}\n\n", step.justification));
    }

    out.push_str(&format!("**Conclusion:** {}\n", explanation.conclusion));
    out
}

fn render_html(explanation: &Explanation) -> String {
    let mut out = String::new();
    out.push_str(&format!("<h1>Proof of {}</h1>\n", explanation.theorem_name));
    out.push_str(&format!("<p><strong>Statement:</strong> <code>{}</code></p>\n", explanation.statement));

    for step in &explanation.steps {
        out.push_str(&format!("<h2>Step {}: {}</h2>\n", step.step_number, step.tactic));
        out.push_str(&format!("<p>{}</p>\n", step.description));
        if let Some(before) = step.before {
            out.push_str(&format!("<p><strong>Before:</strong> <code>{}</code></p>\n", before));
        }
        if let Some(after) = step.after {
            out.push_str(&format!("<p><strong>After:</strong> <code>{}</code></p>\n", after));
        }
        out.push_str(&format!("<p><em>Justification:</em> {}</p>\n", step.justification));
    }

    out.push_str(&format!("<p><strong>Conclusion:</strong> {}</p>\n", explanation.conclusion));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chronos_core::Interner;

    #[test]
    fn test_explain_refl() {
        let mut interner = Interner::new();
        let statement = {
            let mut b = chronos_core::ExprBuilder::new(&mut interner);
            let x = b.var(chronos_core::symbol::intern("x"));
            b.fun(chronos_core::symbol::intern("="), &[x, x])
        };
        let theorem = Theorem {
            name: "test".to_string(),
            statement,
            proof: Proof::Refl(statement),
        };

        let explanation = explain_proof(&interner, &theorem, ExplainFormat::NaturalLanguage);
        assert_eq!(explanation.steps.len(), 1);
        assert_eq!(explanation.steps[0].tactic, "refl");
    }
}