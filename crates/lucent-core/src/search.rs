use crate::{SearchCategory, history::UsageHistory};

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

    fn fuzzy_score(&mut self, pattern: &Pattern, text: &str) -> Option<u32> {
        pattern
            .score(Utf32Str::new(text, &mut self.buffer), &mut self.matcher)
            .map(|score| score as u32)
    }

    pub fn search(
        &mut self,
        items: &[SearchItem],
        query: &str,
        category: SearchCategory,
        history: &UsageHistory,
        limit: usize,
    ) -> Vec<SearchResult> {
        if limit == 0 {
            return Vec::new();
        }

        let query = query.trim().to_lowercase();

        let query_length = query.chars().count();

        let query_chars: Vec<char> = query.chars().collect();

        let pattern = Pattern::parse(&query, CaseMatching::Ignore, Normalization::Smart);

        let mut results = Vec::new();

        let mut distance_buffer = DistanceBuffer::default();

        for (index, item) in items.iter().enumerate() {
            if category == SearchCategory::All {
                if item.category == SearchCategory::Files
                    || item.category == SearchCategory::Clipboard
                {
                    continue;
                }
            } else if category != item.category {
                continue;
            }

            if query.is_empty() {
                results.push(SearchResult {
                    index,
                    score: history.score(&item.id),
                });

                continue;
            }

            let title = item.title.to_lowercase();

            let mut score = if title == query {
                2400
            } else if title.starts_with(&query) {
                1800
            } else if title.contains(&query) {
                1400
            } else {
                0
            };

            if score == 0 {
                if let Some(value) = self.fuzzy_score(&pattern, &item.title) {
                    score = 800 + value.min(350);
                }
            }

            if score == 0 && (3..=48).contains(&query_length) && !query.contains(' ') {
                let allowed = if query_length >= 6 { 2 } else { 1 };

                for word in title.split(|character: char| !character.is_alphanumeric()) {
                    if word.is_empty() {
                        continue;
                    }

                    let length = word.chars().count();

                    if length.abs_diff(query_length) > allowed {
                        continue;
                    }

                    let distance = distance_buffer.distance(&query_chars, word);

                    if distance <= allowed {
                        score = score.max(700 - distance as u32 * 100);
                    }
                }
            }

            if score == 0 {
                let keywords = item.keywords.to_lowercase();

                if keywords.contains(&query) {
                    score = 400;
                } else if query_length >= 3 {
                    if let Some(value) = self.fuzzy_score(&pattern, &item.keywords) {
                        score = 200 + value.min(180);
                    }
                }
            }

            if score == 0 && !item.description.is_empty() {
                let description = item.description.to_lowercase();

                if description.contains(&query) {
                    score = 300;
                }
            }

            if score > 0 {
                let category_bonus = if category == SearchCategory::All
                    && item.category == SearchCategory::Applications
                {
                    80
                } else {
                    0
                };

                results.push(SearchResult {
                    index,
                    score: score + category_bonus + history.score(&item.id).min(100),
                });
            }
        }

        let compare = |a: &SearchResult, b: &SearchResult| {
            b.score
                .cmp(&a.score)
                .then_with(|| items[a.index].title.cmp(&items[b.index].title))
                .then_with(|| a.index.cmp(&b.index))
        };

        if results.len() > limit {
            results.select_nth_unstable_by(limit, compare);

            results.truncate(limit);
        }

        results.sort_unstable_by(compare);

        results
    }
}

#[derive(Default)]
struct DistanceBuffer {
    word: Vec<char>,
    older: Vec<usize>,
    previous: Vec<usize>,
    current: Vec<usize>,
}

impl DistanceBuffer {
    fn distance(&mut self, query: &[char], word: &str) -> usize {
        self.word.clear();
        self.word.extend(word.chars());

        let length = self.word.len();

        self.previous.clear();
        self.previous.extend(0..=length);

        self.current.resize(length + 1, 0);
        self.older.resize(length + 1, 0);

        for i in 1..=query.len() {
            self.current[0] = i;

            for j in 1..=length {
                let cost = usize::from(query[i - 1] != self.word[j - 1]);

                self.current[j] = (self.previous[j] + 1)
                    .min(self.current[j - 1] + 1)
                    .min(self.previous[j - 1] + cost);

                if i > 1
                    && j > 1
                    && query[i - 1] == self.word[j - 2]
                    && query[i - 2] == self.word[j - 1]
                {
                    self.current[j] = self.current[j].min(self.older[j - 2] + 1);
                }
            }

            std::mem::swap(&mut self.older, &mut self.previous);

            std::mem::swap(&mut self.previous, &mut self.current);
        }

        self.previous[length]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(title: &str, category: SearchCategory) -> SearchItem {
        SearchItem {
            id: title.into(),
            title: title.into(),
            description: String::new(),
            keywords: String::new(),
            category,
        }
    }

    #[test]
    fn exact_match_ranks_first() {
        let items = vec![
            item("Firefox Developer Edition", SearchCategory::Applications),
            item("Firefox", SearchCategory::Applications),
        ];

        let mut engine = SearchEngine::new();

        let results = engine.search(
            &items,
            "firefox",
            SearchCategory::All,
            &UsageHistory::default(),
            10,
        );

        assert_eq!(results[0].index, 1);
    }

    #[test]
    fn category_filtering() {
        let items = vec![
            item("Firefox", SearchCategory::Applications),
            item("Firefox Notes.txt", SearchCategory::Files),
        ];

        let mut engine = SearchEngine::new();

        let results = engine.search(
            &items,
            "firefox",
            SearchCategory::Files,
            &UsageHistory::default(),
            10,
        );

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].index, 1);
    }

    #[test]
    fn filename_typo_matching() {
        let items = vec![item("report.pdf", SearchCategory::Files)];

        let mut engine = SearchEngine::new();

        let results = engine.search(
            &items,
            "reprot",
            SearchCategory::Files,
            &UsageHistory::default(),
            10,
        );

        assert_eq!(results.len(), 1);
    }

    #[test]
    fn transposition_distance() {
        let mut buffer = DistanceBuffer::default();

        let query: Vec<char> = "firfeox".chars().collect();

        assert_eq!(buffer.distance(&query, "firefox"), 1,);
    }

    #[test]
    fn result_limit() {
        let items: Vec<SearchItem> = (0..200)
            .map(|index| item(&format!("Document {index}"), SearchCategory::Files))
            .collect();

        let mut engine = SearchEngine::new();

        let results = engine.search(
            &items,
            "document",
            SearchCategory::Files,
            &UsageHistory::default(),
            10,
        );

        assert_eq!(results.len(), 10);
    }
}
