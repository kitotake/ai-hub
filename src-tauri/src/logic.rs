//! Pure helpers: no Tauri runtime needed, so they run under plain `cargo test`.
use ai_hub_logic::{check_navigable, Provider};
use tauri::Url;

pub const SIDEBAR_FULL: f64 = 260.0;
pub const SIDEBAR_COMPACT: f64 = 68.0;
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

pub fn swap_adjacent<T>(items: &mut [T], index: usize, direction: i8) -> Result<bool, String> {
    if index >= items.len() {
        return Err("Unknown instance.".to_string());
    }
    let adjacent = match direction {
        -1 => index.checked_sub(1),
        1 => index.checked_add(1).filter(|next| *next < items.len()),
        _ => return Err("Move direction must be -1 or 1.".to_string()),
    };
    let Some(adjacent) = adjacent else {
        return Ok(false);
    };
    items.swap(index, adjacent);
    Ok(true)
}

/// Redacts paths, queries, and fragments by returning only the host.
pub fn redact(url: &Url) -> String {
    url.host_str().unwrap_or("").to_string()
}

/// Validates a link the user pastes to open inside an instance (e.g. an email sign-in link).
pub fn parse_navigable(input: &str, provider: &Provider) -> Result<Url, String> {
    let url = Url::parse(input.trim()).map_err(|e| format!("Invalid URL: {e}"))?;
    check_navigable(provider, url)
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
    fn redaction_keeps_only_host() {
        assert_eq!(
            redact(&u("https://claude.ai/magic/abc?token=secret#frag")),
            "claude.ai"
        );
    }

    #[test]
    fn pasted_links_are_validated() {
        let claude = ai_hub_logic::provider_or_default("claude");
        assert!(parse_navigable(" https://claude.ai/magic-link#abc ", claude).is_ok());
        assert!(parse_navigable("http://claude.ai/", claude).is_err());
        assert!(parse_navigable("https://claude.ai.evil.com/", claude).is_err());
        assert!(parse_navigable("javascript:alert(1)", claude).is_err());
        assert!(parse_navigable("not a url", claude).is_err());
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

    #[test]
    fn adjacent_move_swaps_once_and_leaves_edges_unchanged() {
        let mut items = vec!["first", "second", "third"];
        assert!(swap_adjacent(&mut items, 1, -1).unwrap());
        assert_eq!(items, ["second", "first", "third"]);
        assert!(swap_adjacent(&mut items, 1, 1).unwrap());
        assert_eq!(items, ["second", "third", "first"]);
        assert!(!swap_adjacent(&mut items, 0, -1).unwrap());
        assert!(!swap_adjacent(&mut items, 2, 1).unwrap());
        assert!(swap_adjacent(&mut items, 0, 0).is_err());
        assert!(swap_adjacent(&mut items, 3, 1).is_err());
    }
}
