//! Small fuzzy matcher used by the launcher. Scores prefer exact word-prefix
//! matches, then contiguous substrings, then ordered subsequences.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub score: i32,
    /// Byte indices in the target that matched.
    pub positions: Vec<usize>,
}

/// Case-insensitive fuzzy match. Returns `None` when any query character is
/// missing from the target, or when the query is empty (score 0).
pub fn fuzzy_match(query: &str, target: &str) -> Option<Match> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(Match { score: 0, positions: Vec::new() });
    }
    let t = target.to_lowercase();
    let q_chars: Vec<char> = q.chars().collect();
    let t_chars: Vec<char> = t.chars().collect();
    let mut qi = 0usize;
    let mut positions = Vec::new();
    let mut score = 0i32;
    let mut consecutive = 0i32;
    let mut first_idx: Option<usize> = None;

    for (ti, &tc) in t_chars.iter().enumerate() {
        if qi < q_chars.len() && tc == q_chars[qi] {
            if first_idx.is_none() {
                first_idx = Some(ti);
            }
            let word_start = ti == 0
                || matches!(t_chars.get(ti.wrapping_sub(1)), Some(' ') | Some('-') | Some('_') | Some('.'))
                || (t_chars[ti].is_uppercase() && target.chars().nth(ti).map(|c| c.is_uppercase()).unwrap_or(false));
            let mut gain = 10;
            if ti == 0 {
                gain += 28;
            } else if word_start {
                gain += 22;
            }
            consecutive += 1;
            gain += (consecutive - 1) * 8;
            score += gain;
            positions.push(ti);
            qi += 1;
            if qi == q_chars.len() {
                break;
            }
        } else {
            consecutive = 0;
        }
    }
    if qi < q_chars.len() {
        return None;
    }
    // Compact matches and early matches are better.
    if let Some(first) = first_idx {
        score -= (first as i32).min(30) / 2;
    }
    score -= (t_chars.len() as i32 - positions.last().copied().unwrap_or(0) as i32).min(20) / 4;
    // Whole-word / prefix bonus.
    if t.starts_with(&q) {
        score += 60;
    } else if t.contains(&q) {
        score += 26;
    }
    Some(Match { score, positions })
}

/// Convenience score wrapper.
pub fn score(query: &str, target: &str) -> Option<i32> {
    fuzzy_match(query, target).map(|m| m.score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_beats_subsequence() {
        let a = score("fire", "Firefox").unwrap();
        let b = score("fire", "File Explorer").unwrap();
        assert!(a > b, "{a} should beat {b}");
    }

    #[test]
    fn ordered_subsequence_matches() {
        assert!(score("crm", "Chrome").is_some());
        assert!(score("zzz", "Chrome").is_none());
    }

    #[test]
    fn empty_query_matches_everything() {
        assert_eq!(score("", "anything"), Some(0));
    }
}
