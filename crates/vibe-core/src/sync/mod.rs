//! Offline-first sync engine (plan Section 7): event log + conflict resolution,
//! MLS catch-up via `sync_complete` WS event.

use crate::models::WsEnvelope;

#[derive(Debug, Clone)]
pub enum SyncEvent {
    MessageSent {
        chat_id: uuid::Uuid,
        local_id: uuid::Uuid,
    },
    MessageReceived(WsEnvelope),
    SettingsChanged,
}

pub struct SyncEngine {
    pending: Vec<SyncEvent>,
    pub last_seq: u64,
}

impl SyncEngine {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
            last_seq: 0,
        }
    }

    pub fn queue(&mut self, ev: SyncEvent) {
        self.pending.push(ev);
    }

    /// Drain pending events once the WS connection is up.
    /// implement replay + MLS epoch monotonicity check on receive (plan Section 8).
    pub fn drain(&mut self) -> Vec<SyncEvent> {
        std::mem::take(&mut self.pending)
    }
}

impl Default for SyncEngine {
    fn default() -> Self {
        Self::new()
    }
}
