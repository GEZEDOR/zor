use crate::config::AppConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: u64,
    pub time_label: String,
    pub lang: String,
    pub text: String,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
}

fn format_local_time() -> String {
    #[repr(C)]
    struct SystemTimeWin {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    }
    let mut st = SystemTimeWin {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!(
        "{:02}.{:02} {:02}:{:02}",
        st.day, st.month, st.hour, st.minute
    )
}

impl HistoryStore {
    pub fn path() -> PathBuf {
        AppConfig::app_dir().join("history.json")
    }

    pub fn load() -> Self {
        if let Ok(raw) = std::fs::read_to_string(Self::path()) {
            if let Ok(store) = serde_json::from_str::<Self>(&raw) {
                return store;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), json);
        }
    }

    pub fn push(&mut self, lang: &str, text: &str, limit: usize) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        self.entries.insert(
            0,
            HistoryEntry {
                id,
                time_label: format_local_time(),
                lang: lang.to_uppercase(),
                text: trimmed.to_string(),
                pinned: false,
            },
        );
        self.apply_limit_inner(limit);
        self.save();
    }

    fn apply_limit_inner(&mut self, limit: usize) -> bool {
        if limit == 0 {
            return false;
        }
        let before = self.entries.len();
        let mut unpinned_count = 0usize;
        self.entries.retain(|e| {
            if e.pinned {
                true
            } else {
                unpinned_count += 1;
                unpinned_count <= limit
            }
        });
        self.entries.len() != before
    }

    pub fn apply_limit(&mut self, limit: usize) {
        if self.apply_limit_inner(limit) {
            self.save();
        }
    }

    pub fn toggle_pin(&mut self, id: u64) -> bool {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.pinned = !e.pinned;
            let now = e.pinned;
            self.save();
            return now;
        }
        false
    }

    pub fn delete(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id || e.pinned);
        self.save();
    }

    pub fn clear(&mut self) {
        self.entries.retain(|e| e.pinned);
        self.save();
    }

    pub fn filtered(&self, query: &str) -> Vec<&HistoryEntry> {
        let q = query.trim().to_lowercase();
        let mut pinned = Vec::new();
        let mut rest = Vec::new();
        for e in &self.entries {
            if !q.is_empty()
                && !e.text.to_lowercase().contains(&q)
                && !e.lang.to_lowercase().contains(&q)
            {
                continue;
            }
            if e.pinned {
                pinned.push(e);
            } else {
                rest.push(e);
            }
        }
        pinned.extend(rest);
        pinned
    }
}
