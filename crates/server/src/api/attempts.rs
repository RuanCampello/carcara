use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

/// the wrong passwords given for each e-mail, which make the next tries wait
/// kept in memory, as only one server uses each database
#[derive(Default)]
pub struct Attempts(Mutex<HashMap<String, Failures>>);

#[derive(Clone, Copy)]
struct Failures {
    count: u32,
    last: Instant,
}

const FREE: u32 = 5;
const FIRST_WAIT: Duration = Duration::from_secs(60);
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);
/// far more than any server has accounts, so that made up e-mails do not fill the memory
const REMEMBERED: usize = 10_000;

impl Attempts {
    /// how long is left until another password can be tried
    pub fn wait(&self, email: &str, now: Instant) -> Option<Duration> {
        let failures = self.0.lock().expect("never poisoned").get(email).copied()?;

        failures.wait().checked_sub(now - failures.last).filter(|left| !left.is_zero())
    }

    pub fn failed(&self, email: &str, now: Instant) {
        let mut attempts = self.0.lock().expect("never poisoned");
        if attempts.len() >= REMEMBERED {
            attempts.retain(|_, failures| now - failures.last < LONGEST_WAIT);
        }
        if attempts.len() < REMEMBERED || attempts.contains_key(email) {
            let failures =
                attempts.entry(email.to_owned()).or_insert(Failures { count: 0, last: now });
            if now - failures.last > LONGEST_WAIT {
                failures.count = 0;
            }
            failures.count += 1;
            failures.last = now;
        }
    }

    pub fn succeeded(&self, email: &str) {
        self.0.lock().expect("never poisoned").remove(email);
    }
}

impl Failures {
    fn wait(self) -> Duration {
        match self.count.checked_sub(FREE) {
            Some(extra) => FIRST_WAIT.saturating_mul(1 << extra.min(4)).min(LONGEST_WAIT),
            None => Duration::ZERO,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_longer_after_each_wrong_password() {
        let attempts = Attempts::default();
        let mut now = Instant::now();
        for _ in 1..FREE {
            attempts.failed("ana", now);
            assert_eq!(attempts.wait("ana", now), None);
        }

        let mut waits = Vec::new();
        for _ in 0..6 {
            attempts.failed("ana", now);
            let wait = attempts.wait("ana", now).unwrap();
            waits.push(wait.as_secs() / 60);
            now += wait;
            assert_eq!(attempts.wait("ana", now), None);
        }
        assert_eq!(waits, [1, 2, 4, 8, 15, 15]);
        assert_eq!(attempts.wait("bia", now), None);

        attempts.failed("ana", now);
        attempts.succeeded("ana");
        assert_eq!(attempts.wait("ana", now), None);
    }
}
