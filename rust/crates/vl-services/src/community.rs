//! What other players report on the Vice Board: the reviews of each port, and what people with
//! the same graphics card typically get.

use crate::net;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use vl_core::settings::Settings;

const REVIEWS_CACHE: &str = "board-reviews.json";
const SESSIONS_CACHE: &str = "board-sessions.json";
const TTL_SECS: i64 = 60 * 60;
/// With fewer reports than this from the very same card, close cards count too.
pub const ENOUGH: usize = 3;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Review {
    pub port: String,
    /// 1 (broken) to 5 (great).
    pub verdict: i64,
    pub fps: Option<f64>,
    pub resolution: String,
    pub issues: Vec<String>,
    pub reached: String,
    pub gpu: String,
    pub cpu: String,
    pub ram_gb: i64,
    pub os: String,
    pub at: i64,
    /// Read once: the page looks at every review each time it is drawn.
    cards: Vec<Model>,
}

/// A shared session, measured by the launcher.
#[derive(Debug, Clone, Default, PartialEq)]
struct Run {
    port: String,
    gpu: String,
    cards: Vec<Model>,
    median: f64,
    low1: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Community {
    reviews: Vec<Review>,
    runs: Vec<Run>,
}

/// What people with a certain card get in a port.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Typical {
    /// Close cards were counted as well.
    pub similar: bool,
    pub reviews: usize,
    pub runs: usize,
    pub fps: Option<Spread>,
    /// The slowest 1% of the frames in shared sessions.
    pub low1: Option<f64>,
    pub verdict: Option<f64>,
    /// Issue ids and in how many reviews they are, most common first.
    pub issues: Vec<(String, usize)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spread {
    /// How many reports it comes from; many reviews name no frame rate.
    pub count: usize,
    pub middle: f64,
    pub low: f64,
    pub high: f64,
}

/// Reads the reviews and sessions into the cache.
pub fn refresh(cache: &Path, base: &str, settings: &Settings) -> Result<(), String> {
    for (path, list, file) in [
        ("reviews/all", "reviews", REVIEWS_CACHE),
        ("sessions?limit=200", "sessions", SESSIONS_CACHE),
    ] {
        net::get_text_cached_with(
            &format!("{base}/api/{path}"),
            Some(settings),
            &cache.join(file),
            TTL_SECS,
            false,
            &|body| serde_json::from_str::<Value>(body).is_ok_and(|answer| answer[list].is_array()),
        )?;
    }
    Ok(())
}

pub fn cached(cache: &Path) -> Community {
    let read = |file: &str| -> Value {
        std::fs::read_to_string(cache.join(file))
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    };
    parse(&read(REVIEWS_CACHE), &read(SESSIONS_CACHE))
}

fn parse(reviews: &Value, sessions: &Value) -> Community {
    let text = |value: &Value, key: &str| value[key].as_str().unwrap_or("").trim().to_owned();
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    Community {
        reviews: list(&reviews["reviews"])
            .iter()
            .map(|item| Review {
                cards: models(&text(item, "gpu")),
                port: text(item, "port"),
                verdict: item["verdict"].as_i64().unwrap_or(0).clamp(0, 5),
                fps: item["fps"].as_f64().filter(|fps| *fps > 0.0),
                resolution: text(item, "resolution"),
                issues: list(&item["issues"])
                    .iter()
                    .filter_map(|issue| Some(issue.as_str()?.to_owned()))
                    .collect(),
                reached: text(item, "reached"),
                gpu: text(item, "gpu"),
                cpu: text(item, "cpu"),
                ram_gb: item["ram_gb"].as_i64().unwrap_or(0),
                os: text(item, "os"),
                at: item["at"].as_i64().unwrap_or(0),
            })
            .collect(),
        runs: list(&sessions["sessions"])
            .iter()
            .map(|item| {
                // "card · processor · memory"
                let machine = text(item, "machine");
                let gpu = machine.split(" \u{b7} ").next().unwrap_or("").to_owned();
                Run {
                    port: text(item, "port"),
                    cards: models(&gpu),
                    gpu,
                    median: item["median"].as_f64().unwrap_or(0.0),
                    low1: item["low1"].as_f64().unwrap_or(0.0),
                }
            })
            // Some ports never tell their frame rate.
            .filter(|run| run.median > 0.0)
            .collect(),
    }
}

impl Community {
    /// The reviews of a port, newest first.
    pub fn reviews_of(&self, port: &str) -> Vec<&Review> {
        let mut found: Vec<&Review> = self
            .reviews
            .iter()
            .filter(|review| review.port.eq_ignore_ascii_case(port))
            .collect();
        found.sort_by_key(|review| std::cmp::Reverse(review.at));
        found
    }

    /// `None` when nobody with this card or a close one said anything about the port.
    pub fn typical(&self, port: &str, gpu: &str) -> Option<Typical> {
        let mine = models(gpu);
        let same = |name: &str, cards: &[Model]| {
            gpu.trim().eq_ignore_ascii_case(name) || shares(&mine, cards)
        };
        let with = |fits: &dyn Fn(&str, &[Model]) -> bool| -> (Vec<&Review>, Vec<&Run>) {
            (
                self.reviews_of(port)
                    .into_iter()
                    .filter(|review| fits(&review.gpu, &review.cards))
                    .collect(),
                self.runs
                    .iter()
                    .filter(|run| run.port.eq_ignore_ascii_case(port) && fits(&run.gpu, &run.cards))
                    .collect(),
            )
        };
        let exact = with(&same);
        let held = exact.0.len() + exact.1.len();
        let mut similar = false;
        let (reviews, runs) = if held >= ENOUGH {
            exact
        } else {
            let wide = with(&|name, cards| same(name, cards) || close(&mine, cards));
            similar = wide.0.len() + wide.1.len() > held;
            wide
        };
        if reviews.is_empty() && runs.is_empty() {
            return None;
        }
        let mut issues: BTreeMap<&str, usize> = BTreeMap::new();
        for issue in reviews.iter().flat_map(|review| &review.issues) {
            *issues.entry(issue).or_default() += 1;
        }
        let mut issues: Vec<(String, usize)> = issues
            .into_iter()
            .map(|(id, count)| (id.to_owned(), count))
            .collect();
        issues.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let verdicts: Vec<f64> = reviews
            .iter()
            .filter(|review| review.verdict > 0)
            .map(|review| review.verdict as f64)
            .collect();
        Some(Typical {
            similar,
            reviews: reviews.len(),
            runs: runs.len(),
            fps: spread(
                reviews
                    .iter()
                    .filter_map(|review| review.fps)
                    .chain(runs.iter().map(|run| run.median))
                    .collect(),
            ),
            low1: spread(
                runs.iter()
                    .map(|run| run.low1)
                    .filter(|low| *low > 0.0)
                    .collect(),
            )
            .map(|low| low.middle),
            verdict: (!verdicts.is_empty())
                .then(|| verdicts.iter().sum::<f64>() / verdicts.len() as f64),
            issues,
        })
    }
}

/// The median, and the half of the reports around it, so one odd report does not count for much.
/// Below four reports it is the lowest and the highest.
fn spread(mut values: Vec<f64>) -> Option<Spread> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let last = values.len() - 1;
    let at = |part: f64| {
        let place = part * last as f64;
        let (low, high) = (
            values[place.floor() as usize],
            values[place.ceil() as usize],
        );
        low + (high - low) * place.fract()
    };
    let edge = if values.len() < 4 { 0.0 } else { 0.25 };
    Some(Spread {
        count: values.len(),
        middle: at(0.5),
        low: at(edge),
        high: at(1.0 - edge),
    })
}

/// One card out of a name: "RTX 5070 Ti Laptop" is 5070 with "ti laptop".
#[derive(Debug, Clone, PartialEq)]
struct Model {
    brand: char,
    number: i32,
    variant: String,
}

/// The cards a name stands for. Linux drivers name a whole family: "Radeon RX 9070/9070 XT".
fn models(name: &str) -> Vec<Model> {
    let lower = name.to_lowercase().replace("(tm)", " ").replace("(r)", " ");
    let brand = if lower.contains("nvidia") || lower.contains("geforce") {
        'n'
    } else if lower.contains("radeon") {
        'a'
    } else if lower.contains("arc") {
        'i'
    } else {
        return Vec::new();
    };
    let mut found: Vec<Model> = Vec::new();
    for word in lower.split([' ', '/']).filter(|word| !word.is_empty()) {
        let bare = word.trim_start_matches(['a', 'b']);
        let digits = bare.len() - bare.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if (3..=4).contains(&digits)
            && let Ok(number) = bare[..digits].parse()
        {
            // The letters round the number: A770, 7900M.
            let letters = format!("{}{}", &word[..word.len() - bare.len()], &bare[digits..]);
            found.push(Model {
                brand,
                number,
                variant: letters,
            });
        } else if matches!(word, "ti" | "super" | "xt" | "xtx" | "gre")
            && let Some(model) = found.last_mut()
        {
            model.variant.push_str(word);
        }
    }
    if lower.contains("laptop") {
        for model in &mut found {
            model.variant.push_str("laptop");
        }
    }
    found
}

fn shares(mine: &[Model], theirs: &[Model]) -> bool {
    mine.iter().any(|model| theirs.contains(model))
}

/// Another version of a card, or the next one up or down in its series.
fn close(mine: &[Model], theirs: &[Model]) -> bool {
    mine.iter().any(|a| {
        theirs.iter().any(|b| {
            // Radeon RX 5000 to 7000 count in hundreds, all others in tens.
            let (series, step) = if a.brand == 'a' && (5000..8000).contains(&a.number) {
                (1000, 100)
            } else {
                (100, 10)
            };
            a.brand == b.brand
                && a.number / series == b.number / series
                && (a.number - b.number).abs() <= step
        })
    })
}

/// Whether two names mean the same graphics card.
pub fn same_card(mine: &str, other: &str) -> bool {
    mine.trim().eq_ignore_ascii_case(other.trim()) || shares(&models(mine), &models(other))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn close_names(mine: &str, other: &str) -> bool {
        close(&models(mine), &models(other))
    }

    #[test]
    fn cards_are_told_apart_and_families_understood() {
        let mine = "NVIDIA GeForce RTX 5070";
        assert!(same_card(mine, "nvidia geforce rtx 5070"));
        for other in [
            "NVIDIA GeForce RTX 5070 Ti",
            "NVIDIA GeForce RTX 5070 Laptop GPU",
            "NVIDIA GeForce RTX 5060",
            "NVIDIA GeForce RTX 5080",
        ] {
            assert!(!same_card(mine, other), "{other}");
            assert!(close_names(mine, other), "{other}");
        }
        for other in [
            "NVIDIA GeForce RTX 5090",
            "NVIDIA GeForce RTX 4070",
            "AMD Radeon RX 9070",
            "Meta Virtual Monitor",
        ] {
            assert!(!close_names(mine, other), "{other}");
        }
        let family = "Radeon RX 9070/9070 XT/9070 GRE";
        assert!(same_card("AMD Radeon RX 9070 XT", family));
        assert!(!same_card("AMD Radeon RX 9060 XT", family));
        assert!(close_names("AMD Radeon RX 6700 XT", "AMD Radeon RX 6800"));
        assert!(!close_names(
            "AMD Radeon RX 6900 XT",
            "AMD Radeon RX 7900 XT"
        ));
        assert!(same_card("AMD Custom GPU 0405", "AMD Custom GPU 0405"));
        assert!(!close_names("AMD Custom GPU 0405", "AMD Custom GPU 0932"));
        assert!(!close_names("", "Unknown GPU"));
        assert!(!same_card(
            "NVIDIA GeForce GTX 1060 6GB",
            "NVIDIA GeForce GTX 1660"
        ));
    }

    #[test]
    fn typical_figures_prefer_the_same_card() {
        let review = |gpu: &str, fps: Value, verdict: i64, issues: Value| json!({"port": "cnf", "gpu": gpu, "fps": fps, "verdict": verdict, "issues": issues, "at": verdict});
        let mut reviews = vec![
            review("NVIDIA GeForce RTX 5070", json!(40), 4, json!(["stutter"])),
            review(
                "NVIDIA GeForce RTX 5070",
                json!(null),
                2,
                json!(["crash", "stutter"]),
            ),
            review("NVIDIA GeForce RTX 5080", json!(90), 5, json!([])),
            review("NVIDIA GeForce RTX 3060", json!(20), 1, json!([])),
        ];
        let runs = json!({"sessions": [
            {"port": "cnf", "machine": "NVIDIA GeForce RTX 5070 \u{b7} CPU \u{b7} 32 GB", "median": 0.0, "low1": 0.0}
        ]});
        let of = |reviews: &[Value], runs: &Value| {
            parse(&json!({"reviews": reviews}), runs).typical("CNF", "NVIDIA GeForce RTX 5070")
        };
        // Two reports and an unmeasured session are too few, so the 5080 counts too.
        let wide = of(&reviews, &runs).unwrap();
        assert!(wide.similar);
        assert_eq!((wide.reviews, wide.runs), (3, 0));
        assert_eq!(wide.fps.unwrap().middle, 65.0);

        let runs = json!({"sessions": [
            {"port": "cnf", "machine": "NVIDIA GeForce RTX 5070 \u{b7} CPU \u{b7} 32 GB", "median": 50.0, "low1": 22.0}
        ]});
        let exact = of(&reviews, &runs).unwrap();
        assert!(!exact.similar);
        assert_eq!((exact.reviews, exact.runs), (2, 1));
        let fps = exact.fps.unwrap();
        assert_eq!((fps.low, fps.middle, fps.high), (40.0, 45.0, 50.0));
        assert_eq!(fps.count, 2);
        assert_eq!(exact.low1, Some(22.0));
        assert_eq!(exact.verdict, Some(3.0));
        assert_eq!(exact.issues[0], ("stutter".to_owned(), 2));

        reviews.drain(..3);
        assert!(of(&reviews, &json!({})).is_none());
    }
}
