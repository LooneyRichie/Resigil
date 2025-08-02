use std::thread;
use std::time::Duration;
use redis::{Commands, RedisResult};

/// ThinkPadMonitor: Monitors a Redis key and prints updates as AI thoughts.
pub struct ThinkPadMonitor;

use std::fs::OpenOptions;
use std::io::Write;
use chrono::Local;

fn log_think_pad(msg: &str) {
    let now = Local::now().format("%Y-%m-%d %H:%M:%S");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open("think_pad.log")
        .unwrap();
    writeln!(file, "[{}] {}", now, msg).unwrap();
}

impl ThinkPadMonitor {
    /// Spawn a thread to monitor the given Redis key and print updates.
    pub fn start(redis_url: &str, key: &str) {
        let url = redis_url.to_string();
        let key = key.to_string();
        thread::spawn(move || {
            log_think_pad(&format!("[ThinkPad] Starting monitor for key '{}' on {}", key, url));
            let client = match redis::Client::open(url.as_str()) {
                Ok(c) => {
                    log_think_pad("[ThinkPad] Connected to Redis");
                    c
                },
                Err(e) => {
                    let msg = format!("[ThinkPad] Redis connection error: {}", e);
                    eprintln!("{}", msg);
                    log_think_pad(&msg);
                    return;
                }
            };
            let mut con = match client.get_connection() {
                Ok(c) => c,
                Err(e) => {
                    let msg = format!("[ThinkPad] Redis connection error: {}", e);
                    eprintln!("{}", msg);
                    log_think_pad(&msg);
                    return;
                }
            };
            let mut last_value = String::new();
            loop {
                let value: RedisResult<String> = con.get(&key);
                match value {
                    Ok(v) => {
                        if v != last_value {
                            let msg = format!("[ThinkPad] Redis AI Thought: {}", v);
                            println!("{}", msg);
                            log_think_pad(&msg);
                            last_value = v.clone();
                        } else {
                            // Log polling even if value didn't change (for full verbosity)
                            log_think_pad("[ThinkPad] Polled, no change");
                        }
                    }
                    Err(e) => {
                        let msg = format!("[ThinkPad] Redis get error: {}", e);
                        eprintln!("{}", msg);
                        log_think_pad(&msg);
                    }
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
    }
}
