use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::http::HeaderMap;

#[derive(Debug)]
pub struct RateLimiter {
    max_requests: usize,
    window: Duration,
    requests: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window_secs: u64) -> Self {
        Self {
            max_requests,
            window: Duration::from_secs(window_secs),
            requests: Mutex::new(HashMap::new()),
        }
    }

    pub fn check(&self, headers: &HeaderMap) -> bool {
        self.check_ip(&client_ip(headers))
    }

    pub fn check_ip(&self, ip: &str) -> bool {
        let now = Instant::now();
        let mut requests = self
            .requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let history = requests.entry(ip.to_owned()).or_default();
        while history
            .front()
            .is_some_and(|timestamp| now.duration_since(*timestamp) >= self.window)
        {
            history.pop_front();
        }
        if history.len() >= self.max_requests {
            return false;
        }
        history.push_back(now);
        true
    }
}

pub fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|value| value.to_str().ok())
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .unwrap_or("local")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use std::{thread::sleep, time::Duration};

    use axum::http::{HeaderMap, HeaderValue};

    use super::{client_ip, RateLimiter};

    #[test]
    fn limits_each_client_in_a_sliding_window() {
        let limiter = RateLimiter::new(2, 1);
        let mut first = HeaderMap::new();
        first.insert(
            "x-forwarded-for",
            HeaderValue::from_static("192.0.2.1, 198.51.100.1"),
        );
        let mut second = HeaderMap::new();
        second.insert("x-real-ip", HeaderValue::from_static("192.0.2.2"));

        assert_eq!(client_ip(&first), "192.0.2.1");
        assert!(limiter.check(&first));
        assert!(limiter.check(&first));
        assert!(!limiter.check(&first));
        assert!(limiter.check(&second));
        assert_eq!(client_ip(&HeaderMap::new()), "local");

        sleep(Duration::from_millis(1_010));
        assert!(limiter.check(&first));
    }

    #[test]
    fn zero_limit_rejects_requests() {
        let limiter = RateLimiter::new(0, 60);
        assert!(!limiter.check_ip("192.0.2.1"));
    }
}
