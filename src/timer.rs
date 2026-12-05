pub const DEFAULT_FOCUS_MINUTES: u64 = 25;
pub const DEFAULT_BREAK_MINUTES: u64 = 5;
pub const MIN_TIMER_MINUTES: u64 = 1;
pub const MAX_TIMER_MINUTES: u64 = 180;

pub fn clamp_timer_minutes(minutes: u64) -> u64 {
    minutes.clamp(MIN_TIMER_MINUTES, MAX_TIMER_MINUTES)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerStatus {
    Idle,
    Running,
    Paused,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerMode {
    Focus,
    Break,
}

impl TimerMode {
    pub fn label(self) -> &'static str {
        match self {
            TimerMode::Focus => "FOCUS",
            TimerMode::Break => "BREAK",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TimerState {
    pub mode: TimerMode,
    pub status: TimerStatus,
    pub total_secs: u64,
    pub remaining_secs: u64,
    pub completed_sessions: u8,
    pub auto_transition: bool,
    pub focus_minutes: u64,
    pub break_minutes: u64,
}

impl Default for TimerState {
    fn default() -> Self {
        Self::with_defaults(DEFAULT_FOCUS_MINUTES, DEFAULT_BREAK_MINUTES, false)
    }
}

impl TimerState {
    pub fn with_defaults(focus_minutes: u64, break_minutes: u64, auto_transition: bool) -> Self {
        let focus_minutes = clamp_timer_minutes(focus_minutes);
        let break_minutes = clamp_timer_minutes(break_minutes);
        let secs = focus_minutes * 60;
        Self {
            mode: TimerMode::Focus,
            status: TimerStatus::Idle,
            total_secs: secs,
            remaining_secs: secs,
            completed_sessions: 0,
            auto_transition,
            focus_minutes,
            break_minutes,
        }
    }

    pub fn default_secs_for(&self, mode: TimerMode) -> u64 {
        let mins = match mode {
            TimerMode::Focus => self.focus_minutes,
            TimerMode::Break => self.break_minutes,
        };
        clamp_timer_minutes(mins) * 60
    }

    pub fn next_mode(&self) -> TimerMode {
        match self.mode {
            TimerMode::Focus => TimerMode::Break,
            TimerMode::Break => TimerMode::Focus,
        }
    }

    pub fn next_phase_minutes(&self) -> u64 {
        match self.next_mode() {
            TimerMode::Focus => self.focus_minutes,
            TimerMode::Break => self.break_minutes,
        }
    }

    pub fn switch_mode(&mut self, mode: TimerMode) {
        self.mode = mode;
        let secs = self.default_secs_for(mode);
        self.total_secs = secs;
        self.remaining_secs = secs;
        self.status = TimerStatus::Idle;
    }

    pub fn adjust_minutes(&mut self, delta: i64) {
        if delta == 0 {
            return;
        }
        let delta_secs = delta * 60;
        let min_secs = (MIN_TIMER_MINUTES * 60) as i64;
        let max_secs = (MAX_TIMER_MINUTES * 60) as i64;
        match self.status {
            TimerStatus::Running | TimerStatus::Paused => {
                let next_rem = if delta_secs >= 0 {
                    (self.remaining_secs as i64 + delta_secs).clamp(1, max_secs) as u64
                } else {
                    (self.remaining_secs as i64 + delta_secs).max(1) as u64
                };
                self.remaining_secs = next_rem;
                self.total_secs = (self.total_secs as i64 + delta_secs)
                    .clamp(min_secs, max_secs)
                    .max(next_rem as i64) as u64;
            }
            TimerStatus::Idle | TimerStatus::Finished => {
                let current_mins = (self.remaining_secs / 60) as i64;
                let next_mins = (current_mins + delta)
                    .clamp(MIN_TIMER_MINUTES as i64, MAX_TIMER_MINUTES as i64)
                    as u64;
                let secs = next_mins * 60;
                self.total_secs = secs;
                self.remaining_secs = secs;
                if self.status == TimerStatus::Finished {
                    self.status = TimerStatus::Idle;
                }
            }
        }
    }

    pub fn start_next_phase(&mut self) {
        let next_mode = self.next_mode();
        self.mode = next_mode;
        let secs = self.default_secs_for(next_mode);
        self.total_secs = secs;
        self.remaining_secs = secs;
        self.status = TimerStatus::Running;
    }

    pub fn toggle_start_pause(&mut self) {
        match self.status {
            TimerStatus::Idle => {
                if self.remaining_secs == 0 {
                    self.remaining_secs = self.total_secs.max(60);
                }
                self.status = TimerStatus::Running;
            }
            TimerStatus::Running => {
                self.status = TimerStatus::Paused;
            }
            TimerStatus::Paused => {
                self.status = TimerStatus::Running;
            }
            TimerStatus::Finished => {
                self.start_next_phase();
            }
        }
    }

    pub fn reset(&mut self) {
        self.remaining_secs = self.total_secs;
        self.status = TimerStatus::Idle;
    }

    pub fn toggle_auto_transition(&mut self) -> bool {
        self.auto_transition = !self.auto_transition;
        self.auto_transition
    }

    /// Advances by 1 second. Returns `true` on the tick that finishes a phase.
    pub fn tick(&mut self) -> bool {
        if self.status != TimerStatus::Running {
            return false;
        }
        if self.remaining_secs > 1 {
            self.remaining_secs -= 1;
            false
        } else {
            if self.mode == TimerMode::Focus {
                self.completed_sessions = (self.completed_sessions % 4) + 1;
            }
            if self.auto_transition {
                self.start_next_phase();
            } else {
                self.remaining_secs = 0;
                self.status = TimerStatus::Finished;
            }
            true
        }
    }
}

pub fn format_mm_ss(secs: u64) -> String {
    let mins = secs / 60;
    let rem = secs % 60;
    format!("{mins:02}:{rem:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_seconds_cleanly() {
        assert_eq!(format_mm_ss(0), "00:00");
        assert_eq!(format_mm_ss(65), "01:05");
        assert_eq!(format_mm_ss(25 * 60), "25:00");
    }

    #[test]
    fn focus_finish_increments_sessions_and_switches_to_break() {
        let mut t = TimerState {
            total_secs: 2,
            remaining_secs: 2,
            ..Default::default()
        };
        t.toggle_start_pause();
        assert_eq!(t.status, TimerStatus::Running);

        assert!(!t.tick());
        assert!(t.tick());
        assert_eq!(t.status, TimerStatus::Finished);
        assert_eq!(t.completed_sessions, 1);

        t.start_next_phase();
        assert_eq!(t.mode, TimerMode::Break);
        assert_eq!(t.status, TimerStatus::Running);
        assert_eq!(t.remaining_secs, 5 * 60);
    }

    #[test]
    fn pause_and_reset_work() {
        let mut t = TimerState::default();
        t.toggle_start_pause();
        assert!(!t.tick());
        assert_eq!(t.remaining_secs, 25 * 60 - 1);

        t.toggle_start_pause();
        assert_eq!(t.status, TimerStatus::Paused);
        assert!(!t.tick());

        t.reset();
        assert_eq!(t.status, TimerStatus::Idle);
        assert_eq!(t.remaining_secs, 25 * 60);
    }

    #[test]
    fn adjust_minutes_clamps_and_updates_total() {
        let mut t = TimerState::default();
        t.adjust_minutes(5);
        assert_eq!(t.remaining_secs, 30 * 60);
        assert_eq!(t.total_secs, 30 * 60);

        t.adjust_minutes(-100);
        assert_eq!(t.remaining_secs, 60);
    }

    #[test]
    fn adjust_minutes_mid_run_preserves_seconds_and_never_increases_on_minus() {
        let mut t = TimerState::default();
        t.toggle_start_pause();
        t.remaining_secs = 12 * 60 + 45;
        t.adjust_minutes(1);
        assert_eq!(t.remaining_secs, 13 * 60 + 45);
        assert_eq!(t.total_secs, 26 * 60);

        t.remaining_secs = 45;
        t.adjust_minutes(-1);
        assert_eq!(t.remaining_secs, 1);
    }

    #[test]
    fn auto_transition_defaults_to_false() {
        let mut t = TimerState::default();
        assert!(!t.auto_transition);
        t.remaining_secs = 1;
        t.toggle_start_pause();

        assert!(t.tick());
        assert_eq!(t.status, TimerStatus::Finished);
        assert_eq!(t.mode, TimerMode::Focus);
        assert_eq!(t.completed_sessions, 1);
    }

    #[test]
    fn auto_transition_chains_focus_and_break() {
        let mut t = TimerState::default();
        assert!(t.toggle_auto_transition());
        t.remaining_secs = 1;
        t.toggle_start_pause();

        // Focus finishes -> immediately starts Break, increments completed_sessions once
        assert!(t.tick());
        assert_eq!(t.mode, TimerMode::Break);
        assert_eq!(t.status, TimerStatus::Running);
        assert_eq!(t.remaining_secs, DEFAULT_BREAK_MINUTES * 60);
        assert_eq!(t.completed_sessions, 1);

        // Break finishes -> immediately starts Focus, does not increment completed_sessions
        t.remaining_secs = 1;
        assert!(t.tick());
        assert_eq!(t.mode, TimerMode::Focus);
        assert_eq!(t.status, TimerStatus::Running);
        assert_eq!(t.remaining_secs, DEFAULT_FOCUS_MINUTES * 60);
        assert_eq!(t.completed_sessions, 1);
    }

    #[test]
    fn disabling_auto_transition_halts_chaining_on_next_completion() {
        let mut t = TimerState::default();
        assert!(t.toggle_auto_transition());
        t.remaining_secs = 1;
        t.toggle_start_pause();
        assert!(t.tick());
        assert_eq!(t.mode, TimerMode::Break);
        assert_eq!(t.status, TimerStatus::Running);

        assert!(!t.toggle_auto_transition());
        t.remaining_secs = 1;
        assert!(t.tick());
        assert_eq!(t.mode, TimerMode::Break);
        assert_eq!(t.status, TimerStatus::Finished);
        assert_eq!(t.remaining_secs, 0);
    }

    #[test]
    fn with_defaults_clamps_and_wires_switch_mode_and_transitions() {
        let mut t = TimerState::with_defaults(50, 10, true);
        assert_eq!(t.mode, TimerMode::Focus);
        assert_eq!(t.status, TimerStatus::Idle);
        assert_eq!(t.focus_minutes, 50);
        assert_eq!(t.break_minutes, 10);
        assert_eq!(t.total_secs, 50 * 60);
        assert_eq!(t.remaining_secs, 50 * 60);

        // Transient adjustment does not overwrite configured defaults
        t.adjust_minutes(5);
        assert_eq!(t.total_secs, 55 * 60);
        assert_eq!(t.remaining_secs, 55 * 60);
        assert_eq!(t.focus_minutes, 50);

        // switch_mode restores configured break / focus minutes
        t.switch_mode(TimerMode::Break);
        assert_eq!(t.status, TimerStatus::Idle);
        assert_eq!(t.total_secs, 10 * 60);
        assert_eq!(t.remaining_secs, 10 * 60);

        t.switch_mode(TimerMode::Focus);
        assert_eq!(t.total_secs, 50 * 60);
        assert_eq!(t.remaining_secs, 50 * 60);

        // auto_transition chains using configured break & focus minutes
        t.remaining_secs = 1;
        t.toggle_start_pause();
        assert!(t.tick());
        assert_eq!(t.mode, TimerMode::Break);
        assert_eq!(t.status, TimerStatus::Running);
        assert_eq!(t.total_secs, 10 * 60);
        assert_eq!(t.remaining_secs, 10 * 60);

        // Finished -> toggle_start_pause calls start_next_phase with configured focus minutes
        t.auto_transition = false;
        t.remaining_secs = 1;
        assert!(t.tick());
        assert_eq!(t.status, TimerStatus::Finished);
        t.toggle_start_pause();
        assert_eq!(t.mode, TimerMode::Focus);
        assert_eq!(t.status, TimerStatus::Running);
        assert_eq!(t.total_secs, 50 * 60);
        assert_eq!(t.remaining_secs, 50 * 60);
    }

    #[test]
    fn with_defaults_clamps_out_of_range_minutes() {
        let low = TimerState::with_defaults(0, 0, false);
        assert_eq!(low.focus_minutes, 1);
        assert_eq!(low.break_minutes, 1);
        assert_eq!(low.total_secs, 60);

        let high = TimerState::with_defaults(500, 999, false);
        assert_eq!(high.focus_minutes, 180);
        assert_eq!(high.break_minutes, 180);
        assert_eq!(high.total_secs, 180 * 60);
    }
}
