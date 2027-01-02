//! Finding older moments that belong to what is being said now. Ranked by shared words (BM25)
//! with a slight preference for the recent, as memory projects such as mem0 and agent-memory
//! do, but here on this computer and without a model.

use std::collections::{HashMap, HashSet};

use super::ChatEntry;

/// Moments scoring less have only everyday words in common.
const ENOUGH: f32 = 4.0;

fn words(text: &str) -> Vec<String> {
    let words = text.to_lowercase();
    let words = words.split(|c: char| !c.is_alphanumeric()).filter(|word| word.chars().count() > 2);
    // "dogs" is about a dog.
    words.map(|word| word.strip_suffix('s').filter(|w| w.len() > 2).unwrap_or(word).into()).collect()
}

/// What the user typed or picked, if that is what `entry` is.
pub fn said_by_user(entry: &ChatEntry) -> Option<&str> {
    let ChatEntry::UserAction { action, .. } = entry else { return None };
    let (_, said) = action.split_once(": \"")?;
    said.rsplit_once('"').map(|(said, _)| said)
}

fn text(entry: &ChatEntry) -> String {
    match entry {
        ChatEntry::UserAction { .. } => said_by_user(entry).unwrap_or_default().into(),
        ChatEntry::CharacterResponse { sayings, .. } => sayings.join(" "),
    }
}

/// The entries that have most to do with `now`, best first, by their number.
pub fn recall(history: &[ChatEntry], now: &ChatEntry) -> Vec<usize> {
    let Some(said) = said_by_user(now) else { return Vec::new() };
    let asked: HashSet<String> = words(said).into_iter().collect();
    if asked.is_empty() || history.is_empty() {
        return Vec::new();
    }
    let mut seen_in: HashMap<&str, f32> = HashMap::new();
    let mut entries = Vec::with_capacity(history.len());
    for entry in history {
        let words = words(&text(entry));
        let mut counts: HashMap<&str, f32> = HashMap::new();
        for word in &words {
            if let Some(word) = asked.get(word) {
                *counts.entry(word).or_insert(0.0) += 1.0;
            }
        }
        for word in counts.keys() {
            *seen_in.entry(word).or_insert(0.0) += 1.0;
        }
        entries.push((words.len() as f32, counts));
    }
    let total = entries.len() as f32;
    let usual = (entries.iter().map(|(length, _)| length).sum::<f32>() / total).max(1.0);
    let mut found: Vec<(usize, f32)> = entries
        .iter()
        .enumerate()
        .map(|(i, (length, counts))| {
            let score: f32 = counts
                .iter()
                .map(|(word, times)| {
                    let n = seen_in[word];
                    let rare = (1.0 + (total - n + 0.5) / (n + 0.5)).ln();
                    rare * times * 2.2 / (times + 1.2 * (0.25 + 0.75 * length / usual))
                })
                .sum();
            // The user's own words count for more than what she made of them.
            let own = if matches!(history[i], ChatEntry::UserAction { .. }) { 1.3 } else { 1.0 };
            (i, score * own * (0.8 + 0.2 * i as f32 / total))
        })
        .filter(|(_, score)| *score >= ENOUGH)
        .collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.into_iter().map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_moment_that_matters() {
        let say = |text: &str| ChatEntry::user_action(format!("Max: \"{text}\""));
        let mut history: Vec<ChatEntry> =
            (0..60).map(|i| say(&format!("I had a long day at work, number {i}, how are you?"))).collect();
        history[7] = say("My sister Clara is learning the cello, she's terrible at it");
        history[20] = ChatEntry::user_action("Max clicked Yuri.");
        assert_eq!(recall(&history, &say("Clara played her cello again!")).first(), Some(&7));
        assert!(recall(&history, &say("How are you?")).is_empty(), "only everyday words");
        assert!(recall(&history, &ChatEntry::user_action("Max clicked Yuri.")).is_empty());
        assert!(recall(&[], &say("Clara")).is_empty());
        assert_eq!(said_by_user(&say("He said \"hi\" to me")), Some("He said \"hi\" to me"));
    }
}
