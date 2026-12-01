pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock before 1970")
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_ms_tracks_the_system_clock() {
        let delta = (now_ms() - chrono::Utc::now().timestamp_millis()).abs();
        assert!(delta < 2_000);
    }
}
