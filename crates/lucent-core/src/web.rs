use crate::{
    SearchCategory,
    quick::{QuickKind, QuickResult},
    search::SearchItem,
};

use url::Url;

struct SearchProvider {
    prefixes: &'static [&'static str],
    name: &'static str,
    endpoint: &'static str,
    parameter: &'static str,
}

const PROVIDERS: &[SearchProvider] = &[
    SearchProvider {
        prefixes: &["google ", "search ", "web "],
        name: "Google",
        endpoint: "https://www.google.com/search",
        parameter: "q",
    },
    SearchProvider {
        prefixes: &["youtube ", "yt "],
        name: "YouTube",
        endpoint: "https://www.youtube.com/results",
        parameter: "search_query",
    },
    SearchProvider {
        prefixes: &["github ", "gh "],
        name: "GitHub",
        endpoint: "https://github.com/search",
        parameter: "q",
    },
    SearchProvider {
        prefixes: &["duckduckgo ", "ddg "],
        name: "DuckDuckGo",
        endpoint: "https://duckduckgo.com/",
        parameter: "q",
    },
    SearchProvider {
        prefixes: &["wikipedia ", "wiki "],
        name: "Wikipedia",
        endpoint: "https://en.wikipedia.org/w/index.php",
        parameter: "search",
    },
    SearchProvider {
        prefixes: &["bing "],
        name: "Bing",
        endpoint: "https://www.bing.com/search",
        parameter: "q",
    },
    SearchProvider {
        prefixes: &["stackoverflow ", "so "],
        name: "Stack Overflow",
        endpoint: "https://stackoverflow.com/search",
        parameter: "q",
    },
    SearchProvider {
        prefixes: &["reddit "],
        name: "Reddit",
        endpoint: "https://www.reddit.com/search/",
        parameter: "q",
    },
    SearchProvider {
        prefixes: &["crates ", "crate "],
        name: "Crates.io",
        endpoint: "https://crates.io/search",
        parameter: "q",
    },
    SearchProvider {
        prefixes: &["npm "],
        name: "npm",
        endpoint: "https://www.npmjs.com/search",
        parameter: "q",
    },
    SearchProvider {
        prefixes: &["maps "],
        name: "Google Maps",
        endpoint: "https://www.google.com/maps/search/",
        parameter: "query",
    },
];

pub fn website_result(title: String, address: String, description: String) -> QuickResult {
    QuickResult {
        item: SearchItem {
            id: format!("website:{address}"),
            title,
            description,
            keywords: String::new(),
            category: SearchCategory::Actions,
        },

        detail: address.clone(),

        kind: QuickKind::Website(address),

        button: "Open Website".into(),

        confirmation: false,

        symbol: "WEB".into(),
    }
}

pub fn validate_url(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;

    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }

    Some(url.to_string())
}

pub fn search(query: &str) -> Option<QuickResult> {
    let query = query.trim();

    if query.is_empty() || query.len() > 4096 {
        return None;
    }

    let lower = query.to_lowercase();

    for provider in PROVIDERS {
        for prefix in provider.prefixes {
            if lower.starts_with(prefix) {
                let value = query[prefix.len()..].trim();

                if value.is_empty() {
                    return None;
                }

                let mut url = Url::parse(provider.endpoint).ok()?;

                if provider.name == "Google Maps" {
                    url.query_pairs_mut().append_pair("api", "1");
                }

                url.query_pairs_mut().append_pair(provider.parameter, value);

                return Some(website_result(
                    format!("Search {} for {}", provider.name, value),
                    url.to_string(),
                    format!("{} Search", provider.name),
                ));
            }
        }
    }

    let address = match lower.as_str() {
        "open github" => "https://github.com/",
        "open youtube" => "https://www.youtube.com/",
        "open gmail" => "https://mail.google.com/",
        "open reddit" => "https://www.reddit.com/",
        "open chatgpt" => "https://chatgpt.com/",
        "open drive" => "https://drive.google.com/",
        "open spotify" => "https://open.spotify.com/",
        _ => return None,
    };

    Some(website_result(
        query.into(),
        address.into(),
        "Website Shortcut".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_search() {
        let result = search("youtube rust tutorial").unwrap();

        assert!(result.detail.contains("search_query=rust+tutorial"));
    }

    #[test]
    fn unsafe_schemes_rejected() {
        assert!(validate_url("javascript:alert(1)").is_none());
        assert!(validate_url("file:///etc/passwd").is_none());
    }

    #[test]
    fn normal_search_untouched() {
        assert!(search("chrome").is_none());
    }
}
