//! Token buckets, one per key or client address.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::Instant;

use crate::error::AppError;

/// Buckets kept before the full ones are dropped.
const MAX_BUCKETS: usize = 10_000;

struct Bucket {
    left: f64,
    at: Instant,
}

/// Allows `per_minute` requests at once, refilled continuously.
pub struct Limiter {
    per_minute: f64,
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl Limiter {
    pub fn new(per_minute: u32) -> Self {
        Self {
            per_minute: f64::from(per_minute.max(1)),
            buckets: Mutex::default(),
        }
    }

    pub fn take(&self, who: &str) -> Result<(), AppError> {
        let now = Instant::now();
        let per_second = self.per_minute / 60.0;
        let mut buckets = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        if buckets.len() >= MAX_BUCKETS {
            let full = self.per_minute;
            buckets.retain(|_, b| b.left + (now - b.at).as_secs_f64() * per_second < full);
            // shortcut: a flood from that many addresses resets every bucket, move the
            // limit to the reverse proxy if it happens.
            if buckets.len() >= MAX_BUCKETS {
                buckets.clear();
            }
        }
        let b = buckets.entry(who.to_owned()).or_insert(Bucket {
            left: self.per_minute,
            at: now,
        });
        b.left = (b.left + (now - b.at).as_secs_f64() * per_second).min(self.per_minute);
        b.at = now;
        if b.left < 1.0 {
            return Err(AppError::RateLimited(
                ((1.0 - b.left) / per_second).ceil() as u64
            ));
        }
        b.left -= 1.0;
        Ok(())
    }
}

/// One IPv6 customer holds a whole /64: it counts as one client.
pub fn client_id(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        v4 => v4.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_empties_for_one_client_only() {
        let limiter = Limiter::new(2);
        assert!(limiter.take("a").is_ok() && limiter.take("a").is_ok());
        assert!(matches!(
            limiter.take("a"),
            Err(AppError::RateLimited(1..=30))
        ));
        assert!(limiter.take("b").is_ok());
        let id = |s: &str| client_id(s.parse().unwrap());
        assert_eq!(id("2001:db8::1"), id("2001:db8::2"));
        assert_eq!(id("::ffff:10.0.0.1"), "10.0.0.1");
    }
}
