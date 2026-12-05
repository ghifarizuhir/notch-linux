use std::sync::OnceLock;
use std::time::{Duration, Instant};

static ENABLED: OnceLock<bool> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();

fn parse_env_flag(val: Option<&str>) -> bool {
    matches!(
        val.map(str::trim),
        Some("1" | "true" | "TRUE" | "yes" | "YES")
    )
}

/// Returns `true` when `NOTCH_PERF=1` is set in the environment.
#[inline]
pub fn enabled() -> bool {
    *ENABLED.get_or_init(|| {
        let on = parse_env_flag(std::env::var("NOTCH_PERF").ok().as_deref());
        if on {
            let _ = START.set(Instant::now());
            eprintln!("[perf] NOTCH_PERF enabled — logging hover/click/X11/media/frame timings");
        }
        on
    })
}

#[inline]
pub fn now() -> Option<Instant> {
    if enabled() {
        Some(Instant::now())
    } else {
        None
    }
}

#[inline]
pub fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

pub fn log(msg: &str) {
    if !enabled() {
        return;
    }
    let elapsed_s = START
        .get_or_init(Instant::now)
        .elapsed()
        .as_secs_f64();
    eprintln!("[perf +{elapsed_s:7.3}s] {msg}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_perf_env_flag() {
        assert!(parse_env_flag(Some("1")));
        assert!(parse_env_flag(Some("true")));
        assert!(parse_env_flag(Some(" YES ")));
        assert!(!parse_env_flag(Some("0")));
        assert!(!parse_env_flag(Some("false")));
        assert!(!parse_env_flag(None));
    }
}
