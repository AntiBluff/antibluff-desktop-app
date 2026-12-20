//! Daily-audit schedule actions and keyboard time-nudging.

use crate::audit_schedule::{
    self, audit_slot_due, format_audit_time, parse_audit_time, step_audit_time, time_part_at,
    time_part_range,
};
use crate::views::AntiBluffMainWindow;
use chrono::Local;
use gpui_kit::{Context, KeyDownEvent, Window};

impl AntiBluffMainWindow {
    /// Turns the daily audit on or off, saving the run time with it, and
    /// registers the OS schedule — a catch-up audit starts now when today's
    /// slot is already due.
    pub(super) fn set_scheduled_audit(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let minutes = parse_audit_time(&self.audit_time_val);
        let start_now = {
            let mut guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            if let Some(minutes) = minutes {
                guard.config.scheduled_audit_minutes = minutes;
            }
            guard.config.scheduled_audit_enabled = enabled;
            guard.save_config();
            self.store_audit_schedule(&mut guard)
        };
        if start_now
            && let Err(err) = audit_schedule::spawn_scheduled_audit()
            && let Ok(mut guard) = self.state.lock()
        {
            guard.audit_schedule_error = err.to_string();
            guard.status_banner = format!("Failed to start the daily audit: {err}");
        }
        self.shield_cache = None;
        cx.notify();
    }

    /// Steps the hour or minute under the cursor by `delta` and commits the
    /// new run time.
    pub(super) fn nudge_audit_time(
        &mut self,
        delta: i16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (text, cursor) = {
            let input = self.audit_time_input.read(cx);
            (input.value().to_string(), input.cursor())
        };
        let part = time_part_at(&text, cursor);
        let current = parse_audit_time(&text).unwrap_or_else(|| {
            self.state
                .lock()
                .ok()
                .map(|guard| guard.config.scheduled_audit_minutes)
                .unwrap_or(9 * 60)
        });
        let formatted = format_audit_time(step_audit_time(current, part, delta));
        let range = time_part_range(part);
        self.audit_time_val = formatted.clone();
        self.audit_time_input.update(cx, |input, cx| {
            input.set_value(formatted, window, cx);
            input.set_selected_range(range, cx);
        });
        self.commit_audit_time(cx);
    }

    /// Saves a well-formed run time and re-registers the OS schedule when the
    /// audit is on.
    pub(crate) fn commit_audit_time(&mut self, cx: &mut Context<Self>) {
        let Some(minutes) = parse_audit_time(&self.audit_time_val) else {
            return;
        };
        let start_now = {
            let mut guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            if guard.config.scheduled_audit_minutes == minutes {
                return;
            }
            guard.config.scheduled_audit_minutes = minutes;
            guard.save_config();
            if guard.config.scheduled_audit_enabled {
                self.store_audit_schedule(&mut guard)
            } else {
                false
            }
        };
        if start_now
            && let Err(err) = audit_schedule::spawn_scheduled_audit()
            && let Ok(mut guard) = self.state.lock()
        {
            guard.status_banner = format!("Failed to start the daily audit: {err}");
        }
        self.shield_cache = None;
        cx.notify();
    }

    /// Saves the OS job. Returns true when today's slot is already due and the job registered.
    fn store_audit_schedule(&self, guard: &mut crate::state::RuntimeAppState) -> bool {
        match audit_schedule::sync_os_schedule(&guard.config) {
            Ok(message) => {
                guard.audit_schedule_error.clear();
                guard.status_banner = message;
                guard.config.scheduled_audit_enabled
                    && audit_slot_due(
                        Local::now(),
                        guard.config.scheduled_audit_minutes,
                        guard.config.last_scheduled_audit_day.as_deref(),
                    )
            }
            Err(err) => {
                guard.audit_schedule_error = err.to_string();
                guard.status_banner = format!("Failed to register the daily audit: {err}");
                false
            }
        }
    }
}

/// Unmodified Up moves the time forward. Unmodified Down moves it back.
pub(super) fn audit_time_arrow(event: &KeyDownEvent) -> Option<i16> {
    let modifiers = &event.keystroke.modifiers;
    if modifiers.control
        || modifiers.alt
        || modifiers.platform
        || modifiers.function
        || modifiers.shift
    {
        return None;
    }
    match event.keystroke.key.as_str() {
        "up" => Some(1),
        "down" => Some(-1),
        _ => None,
    }
}
