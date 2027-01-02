//! Semantic prompt classification and conservative, append-only enhancement.

const MARKER: &str = "Suggested approach (if consistent with the request):";
const TASKS: [(&str, &str, [&str; 2]); 5] = [
    (
        "debugging",
        "Locate the root cause, reproduce the issue where possible, make the smallest appropriate fix and verify it.",
        ["Fix the login crash and explain the error", "Investigate a failing test or unexpected behavior"],
    ),
    (
        "feature",
        "Inspect existing conventions, implement the requested behavior and verify the relevant paths.",
        ["Implement a new login form or API endpoint", "Add a feature to the existing application"],
    ),
    (
        "refactoring",
        "Preserve behavior and public interfaces unless the request explicitly changes them; verify regressions.",
        ["Refactor duplicated code without changing behavior", "Simplify the existing implementation and improve maintainability"],
    ),
    (
        "architecture",
        "Identify dependencies and trade-offs, then outline a practical implementation and verification plan.",
        ["Design a distributed gateway with queues and fault tolerance", "Plan a system architecture and database migration"],
    ),
    (
        "explanation",
        "Explain the relevant concepts and cite existing code where useful; avoid unrelated changes.",
        ["Explain what this function does and how it works", "Review the design and answer a question about the code"],
    ),
];
const COMPLEXITY: [(&str, [&str; 2]); 3] = [
    ("simple", ["Rename a variable or change a button color", "Fix a small typo or explain a single function"]),
    ("moderate", ["Implement authentication and associated tests", "Debug an API failure involving several related components"]),
    ("complex", ["Design a distributed inference gateway and failure recovery", "Migrate an entire application architecture across many files"]),
];

pub(crate) fn eligible(prompt: &str) -> bool {
    let prompt = prompt.trim();
    !prompt.is_empty()
        && !prompt.starts_with(['/', '!'])
        && !prompt.contains(MARKER)
        && prompt.chars().count() <= 600
        && prompt.split_whitespace().count() <= 100
}

pub(crate) fn examples(prompt: &str) -> Vec<&str> {
    std::iter::once(prompt)
        .chain(TASKS.iter().flat_map(|(_, _, examples)| examples.iter().copied()))
        .chain(COMPLEXITY.iter().flat_map(|(_, examples)| examples.iter().copied()))
        .collect()
}

fn cosine(a: &[f64], b: &[f64]) -> Option<f64> {
    if a.len() != 384 || b.len() != 384 {
        return None;
    }
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let score = dot / (norm(a) * norm(b));
    score.is_finite().then_some(score)
}

fn best(query: &[f64], examples: &[Vec<f64>]) -> Option<usize> {
    let mut scores = examples
        .chunks_exact(2)
        .enumerate()
        .map(|(index, pair)| {
            let score = cosine(query, &pair[0])?.max(cosine(query, &pair[1])?);
            Some((index, score))
        })
        .collect::<Option<Vec<_>>>()?;
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (index, score) = *scores.first()?;
    let runner_up = scores.get(1)?.1;
    // Similarity and margin are conservative starting heuristics, not calibrated probabilities.
    (score >= 0.30 && score - runner_up >= 0.025).then_some(index)
}

pub(crate) fn enhance(prompt: &str, vectors: &[Vec<f64>]) -> Option<String> {
    if !eligible(prompt) || vectors.len() != 1 + TASKS.len() * 2 + COMPLEXITY.len() * 2 {
        return None;
    }
    let query = &vectors[0];
    let split = 1 + TASKS.len() * 2;
    let task = best(query, &vectors[1..split])?;
    let complexity = best(query, &vectors[split..])
        .map(|index| COMPLEXITY[index].0)
        .unwrap_or("uncertain");
    let (label, approach, _) = TASKS[task];
    Some(format!(
        "{prompt}\n\n{MARKER}\nEstimated task: {label}; complexity: {complexity}.\n{approach}\nHonor the original scope, constraints and permission mode. If these suggestions conflict with the request, ignore them."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vector(index: usize) -> Vec<f64> {
        let mut v = vec![0.; 384];
        v[index] = 1.;
        v
    }

    #[test]
    fn classifies_and_preserves_exact_prompt() {
        let prompt = "Fix login bug; do not change the API.";
        let mut vectors = vec![vector(0)];
        vectors.extend((0..TASKS.len()).flat_map(|i| [vector(i), vector(i)]));
        vectors.extend([vector(5), vector(5), vector(0), vector(0), vector(6), vector(6)]);
        let result = enhance(prompt, &vectors).unwrap();
        assert!(result.starts_with(prompt));
        assert!(result.contains("debugging; complexity: moderate"));
        assert!(!eligible(&result));
    }

    #[test]
    fn uncertainty_and_commands_are_not_rewritten() {
        let vectors = vec![vector(0); 17];
        assert!(enhance("Fix login", &vectors).is_none());
        for input in ["", "/resume", "!ls", "   /rename", MARKER] {
            assert!(!eligible(input));
        }
        assert!(!eligible(&"a".repeat(601)));
        assert!(enhance("Fix login", &[]).is_none());
    }
}
