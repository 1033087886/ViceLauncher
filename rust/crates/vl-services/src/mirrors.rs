//! Copies of ports whose GitHub repository is gone. GTA HUB keeps them under one fixed address.

use serde_json::Value;
use vl_core::settings::Settings;

/// On unless the player turned it off in Settings.
pub fn enabled(settings: &Settings) -> bool {
    settings.boolean("useMirrors", true)
}

/// Owner and name of a GitHub repository, from `owner/name` or its address.
fn github_parts(repo: &str) -> Option<(&str, &str)> {
    let repo = repo.trim().trim_end_matches('/');
    let path = match repo.split_once("://") {
        Some((_, rest)) => {
            let (host, path) = rest.split_once('/')?;
            if !matches!(
                host.to_ascii_lowercase().as_str(),
                "github.com" | "www.github.com"
            ) {
                return None;
            }
            path
        }
        None => repo.strip_prefix("github.com/").unwrap_or(repo),
    };
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let name = name.strip_suffix(".git").unwrap_or(name);
    let plain = |text: &str| {
        !text.is_empty()
            && !text.starts_with('.')
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
    };
    (parts.next().is_none() && plain(owner) && plain(name)).then_some((owner, name))
}

/// Whether an answer means the repository is gone, not that GitHub is busy or out of reach.
fn says_gone(error: &str) -> bool {
    error.ends_with("HTTP 404") || error.ends_with("HTTP 410") || error.ends_with("HTTP 451")
}

/// The copy to use instead of `repo`. None while GitHub still has the repository, when GitHub
/// cannot be asked, or when there is no copy.
pub fn find(repo: &str, settings: &Settings) -> Option<String> {
    find_with(repo, settings, |url| {
        crate::net::get_json(url, Some(settings))
    })
}

fn find_with(
    repo: &str,
    settings: &Settings,
    ask: impl Fn(&str) -> Result<Value, String>,
) -> Option<String> {
    if !enabled(settings) {
        return None;
    }
    let (owner, name) = github_parts(repo)?;
    let gone = ask(&format!("https://api.github.com/repos/{owner}/{name}"))
        .is_err_and(|error| says_gone(&error));
    if !gone {
        return None;
    }
    ask(&format!(
        "https://git.gtahub.st/api/v1/repos/github/{owner}--{name}"
    ))
    .ok()?;
    Some(format!("https://git.gtahub.st/github/{owner}--{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COPY: &str = "https://git.gtahub.st/github/someone--port";

    fn answers(github: &'static str, hub: bool) -> impl Fn(&str) -> Result<Value, String> {
        move |url| {
            if url.starts_with("https://api.github.com/") {
                if github.is_empty() {
                    Ok(Value::Null)
                } else {
                    Err(format!("{url}: {github}"))
                }
            } else if hub {
                Ok(Value::Null)
            } else {
                Err(format!("{url}: HTTP 404"))
            }
        }
    }

    #[test]
    fn only_a_repository_that_is_gone_gets_a_copy() {
        let settings = Settings::empty();
        let find = |repo, github, hub| find_with(repo, &settings, answers(github, hub));
        for repo in [
            "someone/port",
            "https://github.com/someone/port.git",
            "github.com/someone/port/",
        ] {
            assert_eq!(find(repo, "HTTP 451", true).as_deref(), Some(COPY));
        }
        assert_eq!(
            find("someone/port", "HTTP 404", true).as_deref(),
            Some(COPY)
        );
        assert_eq!(find("someone/port", "HTTP 404", false), None);
        assert_eq!(find("someone/port", "", true), None);
        assert_eq!(find("someone/port", "HTTP 503", true), None);
        assert_eq!(find("someone/port", "timed out", true), None);
        for other in [
            "https://codeberg.org/a/b",
            "rad:z2K8@host",
            "a/b/c",
            "",
            "../b",
        ] {
            assert_eq!(find(other, "HTTP 404", true), None, "{other}");
        }
    }

    #[test]
    fn the_setting_turns_it_off() {
        let settings = Settings::parse(r#"{"useMirrors":false}"#).unwrap();
        assert_eq!(
            find_with("someone/port", &settings, answers("HTTP 451", true)),
            None
        );
    }
}
