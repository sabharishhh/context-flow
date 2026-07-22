//! Per-device daily rate limiting (§4). Standard and premium tiers each have
//! their own daily quota. Counts reset at UTC midnight (a simple, predictable
//! boundary; the exact reset policy is a tuning detail, not architecture).
//!
//! In-memory, like auth — consistent with §1's no-persistence stance. Counts
//! reset on restart too, which only ever benefits the user, so it's safe.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::contract::ModelTier;

/// Number of whole days since the Unix epoch, in UTC. The "current day" key.
fn day_index(now_secs: u64) -> u64 {
    now_secs / 86_400
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

struct Counter {
    day: u64,
    standard_used: u32,
    premium_used: u32,
}

pub struct RateLimiter {
    quota_standard: u32,
    quota_premium: u32,
    // device_id -> counter
    counters: Mutex<HashMap<String, Counter>>,
}

/// Outcome of a rate-limit check. `Allowed` has already incremented the count.
#[derive(Debug, PartialEq, Eq)]
pub enum RateDecision {
    Allowed,
    Exceeded,
}

impl RateLimiter {
    pub fn new(quota_standard: u32, quota_premium: u32) -> Self {
        Self {
            quota_standard,
            quota_premium,
            counters: Mutex::new(HashMap::new()),
        }
    }

    /// Check-and-increment for a device on a tier. Uses the real clock.
    pub fn check(&self, device_id: &str, tier: ModelTier) -> RateDecision {
        self.check_at(device_id, tier, now_secs())
    }

    /// Testable core: same logic, explicit clock.
    pub fn check_at(&self, device_id: &str, tier: ModelTier, now: u64) -> RateDecision {
        let today = day_index(now);
        let mut map = self.counters.lock().unwrap();
        let c = map.entry(device_id.to_string()).or_insert(Counter {
            day: today,
            standard_used: 0,
            premium_used: 0,
        });

        // New day → reset both counters.
        if c.day != today {
            c.day = today;
            c.standard_used = 0;
            c.premium_used = 0;
        }

        let (used, quota) = match tier {
            ModelTier::Standard => (&mut c.standard_used, self.quota_standard),
            ModelTier::Premium => (&mut c.premium_used, self.quota_premium),
        };

        if *used >= quota {
            RateDecision::Exceeded
        } else {
            *used += 1;
            RateDecision::Allowed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_700_000_000; // arbitrary fixed "today"

    #[test]
    fn allows_up_to_quota_then_blocks() {
        let rl = RateLimiter::new(3, 1);
        for _ in 0..3 {
            assert_eq!(rl.check_at("dev", ModelTier::Standard, T0), RateDecision::Allowed);
        }
        assert_eq!(rl.check_at("dev", ModelTier::Standard, T0), RateDecision::Exceeded);
    }

    #[test]
    fn tiers_are_counted_separately() {
        let rl = RateLimiter::new(1, 1);
        assert_eq!(rl.check_at("dev", ModelTier::Standard, T0), RateDecision::Allowed);
        // Standard exhausted, but premium still has its own budget.
        assert_eq!(rl.check_at("dev", ModelTier::Premium, T0), RateDecision::Allowed);
        assert_eq!(rl.check_at("dev", ModelTier::Standard, T0), RateDecision::Exceeded);
        assert_eq!(rl.check_at("dev", ModelTier::Premium, T0), RateDecision::Exceeded);
    }

    #[test]
    fn resets_on_new_day() {
        let rl = RateLimiter::new(1, 1);
        assert_eq!(rl.check_at("dev", ModelTier::Standard, T0), RateDecision::Allowed);
        assert_eq!(rl.check_at("dev", ModelTier::Standard, T0), RateDecision::Exceeded);
        // Next day (add 86_400s) → fresh quota.
        let tomorrow = T0 + 86_400;
        assert_eq!(rl.check_at("dev", ModelTier::Standard, tomorrow), RateDecision::Allowed);
    }

    #[test]
    fn devices_are_independent() {
        let rl = RateLimiter::new(1, 1);
        assert_eq!(rl.check_at("dev-a", ModelTier::Standard, T0), RateDecision::Allowed);
        assert_eq!(rl.check_at("dev-b", ModelTier::Standard, T0), RateDecision::Allowed);
    }
}
