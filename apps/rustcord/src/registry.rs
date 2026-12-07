//! DIsRust does not use RustCord's external user registry.
//! The network transport, account hashing and configurable server URL have
//! been removed. The types below remain for the existing badge UI and events.
use crate::backend::Emitter;
use discord::model::Id;
use std::time::Duration;

pub const ONLINE_FOR_SECS: u64 = 660;
pub const ANSWER_FRESH_FOR: Duration = Duration::from_secs(300);

/// No build-time or runtime setting can enable an external registry.
pub fn url() -> Option<String> { None }

#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub now: u64,
    pub users: Vec<(Id, Option<(u64, u64)>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Membership {
    pub joined: u64,
    pub online: bool,
}

// Ignore legacy backend commands without sending any data.
pub async fn run(_em: Emitter, _me: Id, _share: bool) {}
pub async fn ask(_em: Emitter, _users: Vec<Id>) {}

#[cfg(test)]
mod tests {
    #[test]
    fn registry_is_unavailable() {
        assert!(super::url().is_none());
    }
}
