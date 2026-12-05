//! Lets a support session that dropped for a moment come back without a new Accept.
//!
//! The customer's PC (the server side) remembers each accepted session by the admin's ID plus
//! the random session number the admin's window picked for its whole life. When the connection
//! drops without either side closing it on purpose, a login with the same pair is let in
//! without asking for up to `WINDOW`. A session someone closed on purpose (Disconnect on either
//! side, or the admin closing the window) is never resumed.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

/// How long a dropped session can come back without a new Accept.
pub const WINDOW: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Accepted and still connected (how many connections share the key).
    Live(u32),
    Dropped(Instant),
    Closed(Instant),
}

type Key = (String, u64);

lazy_static::lazy_static! {
    static ref SESSIONS: Mutex<HashMap<Key, State>> = Default::default();
}

fn key(peer_id: &str, session_id: u64) -> Option<Key> {
    (!peer_id.is_empty() && session_id != 0).then(|| (peer_id.to_owned(), session_id))
}

fn tidy(map: &mut HashMap<Key, State>) {
    map.retain(|_, s| match s {
        State::Live(_) => true,
        State::Dropped(t) | State::Closed(t) => t.elapsed() < WINDOW * 3,
    });
}

/// The customer accepted this session (or it resumed).
pub fn accepted(peer_id: &str, session_id: u64) {
    let Some(k) = key(peer_id, session_id) else { return };
    let mut map = SESSIONS.lock().unwrap();
    tidy(&mut map);
    let n = match map.get(&k) {
        Some(State::Live(n)) => n + 1,
        _ => 1,
    };
    map.insert(k, State::Live(n));
}

/// An accepted connection ended. Unless it was closed on purpose, the session may resume.
pub fn ended(peer_id: &str, session_id: u64) {
    let Some(k) = key(peer_id, session_id) else { return };
    let mut map = SESSIONS.lock().unwrap();
    if let Some(State::Live(n)) = map.get(&k).copied() {
        let next = if n > 1 { State::Live(n - 1) } else { State::Dropped(Instant::now()) };
        map.insert(k, next);
    }
}

/// Someone closed this session on purpose: the next login must be accepted again.
pub fn closed(peer_id: &str, session_id: u64) {
    let Some(k) = key(peer_id, session_id) else { return };
    SESSIONS.lock().unwrap().insert(k, State::Closed(Instant::now()));
}

/// True if a login with this pair may skip the Accept window.
pub fn may_resume(peer_id: &str, session_id: u64) -> bool {
    let Some(k) = key(peer_id, session_id) else { return false };
    let mut map = SESSIONS.lock().unwrap();
    tidy(&mut map);
    match map.get(&k) {
        // The old connection hasn't noticed the drop yet.
        Some(State::Live(_)) => true,
        Some(State::Dropped(t)) => t.elapsed() < WINDOW,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_session_resumes_closed_does_not() {
        let id = "resume-test-1";
        assert!(!may_resume(id, 7));
        accepted(id, 7);
        assert!(may_resume(id, 7));
        ended(id, 7);
        assert!(may_resume(id, 7));
        // Another window of the same admin (other session number) must still ask.
        assert!(!may_resume(id, 8));
        closed(id, 7);
        assert!(!may_resume(id, 7));
        // A closed session doesn't come back when the connection loop ends afterwards.
        ended(id, 7);
        assert!(!may_resume(id, 7));
    }

    #[test]
    fn stays_live_while_another_connection_is_open() {
        let id = "resume-test-2";
        accepted(id, 9);
        accepted(id, 9);
        ended(id, 9);
        assert_eq!(SESSIONS.lock().unwrap().get(&(id.to_owned(), 9)), Some(&State::Live(1)));
        ended(id, 9);
        assert!(matches!(
            SESSIONS.lock().unwrap().get(&(id.to_owned(), 9)),
            Some(State::Dropped(_))
        ));
    }

    #[test]
    fn empty_id_or_zero_session_never_resumes() {
        accepted("", 5);
        assert!(!may_resume("", 5));
        accepted("resume-test-3", 0);
        assert!(!may_resume("resume-test-3", 0));
    }

    #[test]
    fn old_drop_does_not_resume() {
        let k = ("resume-test-4".to_owned(), 3);
        SESSIONS
            .lock()
            .unwrap()
            .insert(k.clone(), State::Dropped(Instant::now() - WINDOW - Duration::from_secs(1)));
        assert!(!may_resume(&k.0, k.1));
    }
}
