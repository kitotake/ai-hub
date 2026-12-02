//! Pure helpers: no Tauri runtime needed, so they run under plain `cargo test`.
use tauri::Url;

pub const SIDEBAR_FULL: f64 = 260.0;
pub const SIDEBAR_COMPACT: f64 = 68.0;
pub const HOME: &str = "https://claude.ai/";
pub const MAX_NAME_CHARS: usize = 40;
pub const MAX_ACCOUNTS: usize = 20;
pub const DEFAULT_WINDOW: (f64, f64) = (1280.0, 820.0);
pub const MIN_WINDOW: (f64, f64) = (720.0, 480.0);
const MAX_WINDOW: (f64, f64) = (7680.0, 4320.0);

/// Saved window sizes come from a user-editable file: never trust them blindly.
pub fn clamp_window_size(w: f64, h: f64) -> (f64, f64) {
    if !w.is_finite() || !h.is_finite() {
        return DEFAULT_WINDOW;
    }
    (
        w.clamp(MIN_WINDOW.0, MAX_WINDOW.0),
        h.clamp(MIN_WINDOW.1, MAX_WINDOW.1),
    )
}

pub fn sidebar_width(compact: bool) -> f64 {
    if compact {
        SIDEBAR_COMPACT
    } else {
        SIDEBAR_FULL
    }
}

/// True when `host` is `domain` or a sub-domain of it (dot boundary, case-insensitive).
pub fn host_matches(host: &str, domain: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == domain || host.ends_with(&format!(".{domain}"))
}

pub fn is_claude_host(host: &str) -> bool {
    ["claude.ai", "claude.com", "anthropic.com"]
        .iter()
        .any(|d| host_matches(host, d))
}

pub fn is_google_host(host: &str) -> bool {
    host_matches(host, "google.com")
}

/// Coarse location of a page. This is NOT proof of authentication.
pub fn classify(url: &Url) -> &'static str {
    match url.scheme() {
        "https" | "http" => {}
        "about" => return "other",
        _ => return "error", // e.g. WebView2 error pages (chrome-error://). Heuristic.
    }
    let host = url.host_str().unwrap_or("");
    if host_matches(host, "google.com") {
        "google"
    } else if host_matches(host, "claude.ai") {
        if url.path().starts_with("/login") {
            "login"
        } else {
            "ready"
        }
    } else {
        "other"
    }
}

/// Top-level navigation policy inside an instance: block local/privileged schemes only.
/// Authentication flows hop across many hosts, so hosts are deliberately NOT restricted.
pub fn nav_scheme_ok(url: &Url) -> bool {
    !matches!(
        url.scheme(),
        "file" | "tauri" | "ipc" | "asset" | "ftp" | "javascript"
    )
}

/// Only the host is ever sent to the UI or logged: paths/queries/fragments can hold tokens.
pub fn redact(url: &Url) -> String {
    url.host_str().unwrap_or("").to_string()
}

/// Validates a link the user pastes to open inside an instance (e.g. an email sign-in link).
pub fn parse_navigable(input: &str) -> Result<Url, String> {
    let url = Url::parse(input.trim()).map_err(|e| format!("Invalid URL: {e}"))?;
    if url.scheme() != "https" {
        return Err("Only https:// links are accepted.".into());
    }
    match url.host_str() {
        Some(h) if is_claude_host(h) => Ok(url),
        _ => Err(
            "Only claude.ai, claude.com or anthropic.com links can be opened inside an instance."
                .into(),
        ),
    }
}

pub fn normalize_name(raw: &str) -> Result<String, String> {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned: String = collapsed.chars().filter(|c| !c.is_control()).collect();
    if cleaned.is_empty() {
        return Err("The name cannot be empty.".into());
    }
    if cleaned.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "The name is limited to {MAX_NAME_CHARS} characters."
        ));
    }
    Ok(cleaned)
}

fn circular_distance(a: u16, b: u16) -> u16 {
    let d = (a % 360).abs_diff(b % 360);
    d.min(360 - d)
}

/// Picks the hue (0..360) farthest from all existing ones so identification colours stay distinct.
pub fn next_hue(existing: &[u16]) -> u16 {
    if existing.is_empty() {
        return 255;
    }
    (0u16..360)
        .step_by(5)
        .max_by_key(|h| {
            existing
                .iter()
                .map(|e| circular_distance(*h, *e))
                .min()
                .unwrap_or(180)
        })
        .unwrap_or(255)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn host_matching_respects_dot_boundary() {
        assert!(host_matches("claude.ai", "claude.ai"));
        assert!(host_matches("www.claude.ai", "claude.ai"));
        assert!(host_matches("CLAUDE.AI.", "claude.ai"));
        assert!(!host_matches("evilclaude.ai", "claude.ai"));
        assert!(!host_matches("claude.ai.evil.com", "claude.ai"));
    }

    #[test]
    fn classify_pages() {
        assert_eq!(classify(&u("https://claude.ai/login")), "login");
        assert_eq!(classify(&u("https://claude.ai/new")), "ready");
        assert_eq!(
            classify(&u("https://accounts.google.com/o/oauth2/v2/auth")),
            "google"
        );
        assert_eq!(classify(&u("https://example.com/")), "other");
        assert_eq!(classify(&u("about:blank")), "other");
        assert_eq!(classify(&u("chrome-error://chromewebdata/")), "error");
    }

    #[test]
    fn navigation_scheme_policy() {
        assert!(nav_scheme_ok(&u("https://claude.ai/")));
        assert!(!nav_scheme_ok(&u("file:///C:/Windows/win.ini")));
        assert!(!nav_scheme_ok(&u("tauri://localhost/")));
    }

    #[test]
    fn redaction_keeps_only_host() {
        assert_eq!(
            redact(&u("https://claude.ai/magic/abc?token=secret#frag")),
            "claude.ai"
        );
    }

    #[test]
    fn pasted_links_are_validated() {
        assert!(parse_navigable(" https://claude.ai/magic-link#abc ").is_ok());
        assert!(parse_navigable("http://claude.ai/").is_err());
        assert!(parse_navigable("https://claude.ai.evil.com/").is_err());
        assert!(parse_navigable("javascript:alert(1)").is_err());
        assert!(parse_navigable("not a url").is_err());
    }

    #[test]
    fn names_are_normalised() {
        assert_eq!(
            normalize_name("  Work \t account \n").unwrap(),
            "Work account"
        );
        assert!(normalize_name("   ").is_err());
        assert!(normalize_name(&"x".repeat(MAX_NAME_CHARS + 1)).is_err());
        assert!(normalize_name(&"x".repeat(MAX_NAME_CHARS)).is_ok());
    }

    #[test]
    fn window_size_is_clamped() {
        assert_eq!(clamp_window_size(1000.0, 700.0), (1000.0, 700.0));
        assert_eq!(clamp_window_size(10.0, 10.0), MIN_WINDOW);
        assert_eq!(clamp_window_size(1e9, 1e9), (7680.0, 4320.0));
        assert_eq!(clamp_window_size(f64::NAN, 500.0), DEFAULT_WINDOW);
        assert_eq!(clamp_window_size(500.0, f64::INFINITY), DEFAULT_WINDOW);
    }

    #[test]
    fn hues_spread_out() {
        let first = next_hue(&[]);
        let second = next_hue(&[first]);
        assert!(circular_distance(first, second) >= 170);
        let third = next_hue(&[first, second]);
        assert!(circular_distance(third, first) >= 80 && circular_distance(third, second) >= 80);
        assert!(next_hue(&[359, 719]) < 360); // tolerates out-of-range input
    }
}
