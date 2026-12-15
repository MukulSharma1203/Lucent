use crate::SearchCategory;

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};

#[derive(Debug, Clone)]
pub struct SearchItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub keywords: String,
    pub category: SearchCategory,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub index: usize,
    pub score: u32,
}

pub struct SearchEngine {
    matcher: Matcher,
    buffer: Vec<char>,
}

impl Default for SearchEngine {
    fn default() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            buffer: Vec::with_capacity(256),
        }
    }
}

impl SearchEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn search(
        &mut self,
        items: &[SearchItem],
        query: &str,
        category: SearchCategory,
        history: &crate::history::UsageHistory,
        limit: usize,
    ) -> Vec<SearchResult> {
        let query = query.trim().to_lowercase();

        let pattern = Pattern::parse(&query, CaseMatching::Ignore, Normalization::Smart);

        let mut results = Vec::new();

        for (index, item) in items.iter().enumerate() {
            if category != SearchCategory::All && category != item.category {
                continue;
            }

            let usage = history.score(&item.id);

            if query.is_empty() {
                results.push(SearchResult {
                    index,
                    score: usage,
                });

                continue;
            }

            let title = item.title.to_lowercase();

            let mut score = 0_u32;

            if title == query {
                score = 2000;
            } else if title.starts_with(&query) {
                score = 1500;
            } else if title.contains(&query) {
                score = 1100;
            }

            if let Some(value) = pattern.score(
                Utf32Str::new(&item.title, &mut self.buffer),
                &mut self.matcher,
            ) {
                score = score.max(600 + (value as u32).min(350));
            }

            if score == 0 {
                let keywords = format!("{} {}", item.keywords, item.description,);

                if let Some(value) = pattern.score(
                    Utf32Str::new(&keywords, &mut self.buffer),
                    &mut self.matcher,
                ) {
                    score = 250 + (value as u32).min(250);
                }
            }

            if query.chars().count() >= 3 {
                for word in title.split_whitespace() {
                    let distance = edit_distance(&query, word);

                    let allowed = if query.chars().count() >= 6 { 2 } else { 1 };

                    if distance <= allowed {
                        score = score.max(550 - distance as u32 * 100);
                    }
                }
            }

            if score > 0 {
                results.push(SearchResult {
                    index,
                    score: score + usage.min(100),
                });
            }
        }

        results.sort_unstable_by(|a, b| {
            b.score.cmp(&a.score).then_with(|| {
                items[a.index]
                    .title
                    .to_lowercase()
                    .cmp(&items[b.index].title.to_lowercase())
            })
        });

        results.truncate(limit);
        results
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();

    let mut previous: Vec<usize> = (0..=b.len()).collect();

    let mut current = vec![0; b.len() + 1];
    let mut older = previous.clone();

    for i in 1..=a.len() {
        current[0] = i;

        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);

            current[j] = (previous[j] + 1)
                .min(current[j - 1] + 1)
                .min(previous[j - 1] + cost);

            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                current[j] = current[j].min(older[j - 2] + 1);
            }
        }

        std::mem::swap(&mut older, &mut previous);
        std::mem::swap(&mut previous, &mut current);
    }

    previous[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_transposed_characters() {
        assert_eq!(edit_distance("firfeox", "firefox"), 1,);
    }

    #[test]
    fn handles_missing_characters() {
        assert_eq!(edit_distance("firefx", "firefox"), 1,);
    }

    #[test]
    fn exact_match_ranks_first() {
        let mut engine = SearchEngine::new();

        let items = vec![
            SearchItem {
                id: "other".into(),
                title: "Firefox Developer Edition".into(),
                description: String::new(),
                keywords: String::new(),
                category: SearchCategory::Applications,
            },
            SearchItem {
                id: "firefox".into(),
                title: "Firefox".into(),
                description: String::new(),
                keywords: String::new(),
                category: SearchCategory::Applications,
            },
        ];

        let history = crate::history::UsageHistory::default();

        let results = engine.search(&items, "firefox", SearchCategory::All, &history, 10);

        assert_eq!(results[0].index, 1);
    }
}
