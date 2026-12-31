//! Tells the user about a new version. Only with their consent, and it never downloads anything.
//!
//! It lives in the window: the engine, and with it the audio, knows nothing about it.
use eframe::egui;
use std::cmp::Ordering;
use std::sync::{Arc, Mutex};

/// `owner/name` on GitHub, set when building a published version. Without it the option is hidden.
pub const REPOSITORY: Option<&str> = option_env!("VOICEGG_REPOSITORY");

#[derive(Default)]
pub struct Updates {
    asked: bool,
    found: Arc<Mutex<Option<String>>>,
}

impl Updates {
    /// The newer version, if there is one.
    pub fn found(&self) -> Option<String> {
        self.found.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Asks GitHub once per window. A failure stays silent: it is not the user's problem.
    pub fn check(&mut self, repository: &'static str, ctx: &egui::Context) {
        if std::mem::replace(&mut self.asked, true) {
            return;
        }
        let (found, ctx) = (self.found.clone(), ctx.clone());
        std::thread::spawn(move || {
            let url = format!("https://api.github.com/repos/{repository}/releases?per_page=20");
            let Some(list) = voicegg_windows::web::text(&url) else {
                return;
            };
            if let Some(tag) = newest(&list, env!("CARGO_PKG_VERSION")) {
                *found.lock().unwrap_or_else(|e| e.into_inner()) = Some(tag);
                ctx.request_repaint();
            }
        });
    }

    #[cfg(test)]
    pub fn pretend(tag: &str) -> Self {
        Self {
            asked: true,
            found: Arc::new(Mutex::new(Some(tag.into()))),
        }
    }
}

/// Built here instead of taken from the answer, so it can only lead to our own page.
pub fn page(repository: &str, tag: &str) -> String {
    format!("https://github.com/{repository}/releases/tag/{tag}")
}

/// The newest published tag above `current`. Stable versions are not offered test ones.
fn newest(releases: &str, current: &str) -> Option<String> {
    let current = Version::parse(current)?;
    let list: Vec<serde_json::Value> = serde_json::from_str(releases).ok()?;
    list.iter()
        .filter(|r| r["draft"] != true)
        .filter_map(|r| r["tag_name"].as_str())
        .filter_map(|tag| Some((Version::parse(tag)?, tag)))
        .filter(|(v, _)| *v > current && (v.test.is_empty() || !current.test.is_empty()))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, tag)| tag.to_owned())
}

/// `v1.2.3` or `1.2.3-alpha.2`, ordered as semver.org says.
#[derive(Debug, PartialEq, Eq)]
struct Version {
    numbers: [u64; 3],
    test: Vec<String>,
}

impl Version {
    fn parse(tag: &str) -> Option<Self> {
        let text = tag.strip_prefix('v').unwrap_or(tag);
        let (numbers, test) = text.split_once('-').unwrap_or((text, ""));
        let mut parts = numbers.split('.').map(|n| n.parse().ok());
        let numbers = [parts.next()??, parts.next()??, parts.next()??];
        let safe = |c: char| c.is_ascii_alphanumeric() || c == '.';
        if parts.next().is_some() || !test.chars().all(safe) {
            return None;
        }
        let test = test.split('.').filter(|p| !p.is_empty());
        Some(Self {
            numbers,
            test: test.map(Into::into).collect(),
        })
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let part = |a: &String, b: &String| match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            _ => a.cmp(b),
        };
        let tests = || match (self.test.is_empty(), other.test.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ => (self.test.iter().zip(&other.test))
                .map(|(a, b)| part(a, b))
                .find(|o| o.is_ne())
                .unwrap_or(self.test.len().cmp(&other.test.len())),
        };
        self.numbers.cmp(&other.numbers).then_with(tests)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_follow_the_standard_order() {
        let order = [
            "0.1.0-alpha",
            "v0.1.0-alpha.2",
            "0.1.0-alpha.10",
            "0.1.0-beta",
            "0.1.0",
            "0.2.0",
            "v0.10.0",
        ];
        for pair in order.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|t| Version::parse(t).unwrap());
            assert!(a < b, "{pair:?}");
        }
        for bad in ["", "1.2", "1.2.3.4", "latest", "1.0.0-a/../b", "1.0.0-a?x"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_newer_published_versions_are_offered() {
        let list = r#"[{"tag_name":"v0.3.0","draft":true},{"tag_name":"v0.2.0-beta"},
            {"tag_name":"v0.1.0"},{"tag_name":"nightly"}]"#;
        assert_eq!(newest(list, "0.1.0-alpha").as_deref(), Some("v0.2.0-beta"));
        assert_eq!(newest(list, "0.0.9").as_deref(), Some("v0.1.0"));
        assert_eq!(newest(list, "0.1.0"), None, "stable users stay on stable");
        assert_eq!(newest(r#"{"message":"Not Found"}"#, "0.0.1"), None);
    }

    /// Needs internet: cargo test -p voicegg -- --ignored
    #[test]
    #[ignore]
    fn github_answers_in_the_expected_format() {
        let url = "https://api.github.com/repos/Rikorose/DeepFilterNet/releases?per_page=20";
        let list = voicegg_windows::web::text(url).unwrap();
        assert!(newest(&list, "0.0.1").is_some());
    }
}
