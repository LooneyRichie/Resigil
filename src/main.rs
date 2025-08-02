mod symbolic_encoder;
mod redis_ai_client;
mod think_pad_monitor;
use symbolic_encoder::SymbolicEncoder;
use redis_ai_client::RedisAIClient;
use think_pad_monitor::ThinkPadMonitor;
use std::io::{self, Write};

use chrono::Local;
use std::fs::{OpenOptions, File};
// use std::io::Write as IoWrite;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

struct ThinkPadLog {
    entries: Vec<String>,
    file: Arc<Mutex<File>>,
}

impl ThinkPadLog {
    fn new() -> Self {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open("think_pad.log")
            .expect("Unable to open think_pad.log");
        Self { entries: Vec::new(), file: Arc::new(Mutex::new(file)) }
    }
    fn log(&mut self, event_type: &str, entry: &str) {
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
        let log_entry = format!("[{}][{}] {}", timestamp, event_type, entry);
        self.entries.push(log_entry.clone());
        if let Ok(mut file) = self.file.lock() {
            let _ = writeln!(file, "{}", log_entry);
        }
    }
    fn show(&self) {
        println!("\n--- Think Pad Log ---");
        for (i, entry) in self.entries.iter().enumerate() {
            println!("{}. {}", i + 1, entry);
        }
        println!("---------------------\n");
    }
    fn get_file_arc(&self) -> Arc<Mutex<File>> {
        Arc::clone(&self.file)
    }
}

fn main() {
    let redis_url = "redis://127.0.0.1:6380/";
    let ai_thought_key = "resigil:ai:thoughts";
    ThinkPadMonitor::start(redis_url, ai_thought_key);

    let mut think_pad = ThinkPadLog::new();
    let mut last_symbolic: Option<Vec<u8>> = None;
    let mut last_key: Option<String> = None;

    // Start AI thought narrator thread
    let file_arc = think_pad.get_file_arc();
    thread::spawn(move || {
        let ai_thoughts = [
            "Analyzing symbolic entropy...",
            "Evaluating quantum resistance...",
            "Simulating neural activation...",
            "Reflecting on encoded structure...",
            "Predicting user intent...",
            "Optimizing symbolic mapping...",
            "Dreaming in tensors...",
            "Synchronizing with RedisAI core...",
            "Generating introspective log...",
            "Awaiting next symbolic challenge...",
        ];
        let mut idx = 0;
        loop {
            thread::sleep(Duration::from_secs(10));
            let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
            let log_entry = format!("[{}][AI] {}", timestamp, ai_thoughts[idx % ai_thoughts.len()]);
            if let Ok(mut file) = file_arc.lock() {
                let _ = writeln!(file, "{}", log_entry);
            }
            idx += 1;
        }
    });

    think_pad.log("SYSTEM", "Starting Resigil CLI");
    let mut redis_client = match RedisAIClient::connect(redis_url) {
        Ok(client) => {
            think_pad.log("SYSTEM", "Connected to Redis successfully.");
            client
        }
        Err(e) => {
            think_pad.log("ERROR", &format!("Failed to connect to Redis: {}", e));
            println!("Redis unavailable. Some features will not work.");
            return;
        }
    };

    loop {
        println!("\nResigil Menu:");
        println!("1. Encode a string");
        println!("2. Encode a file");
        println!("3. Store symbolic output in Redis");
        println!("4. Execute symbolic sigil file");
        println!("5. View Think Pad log");
        println!("6. Exit");
        print!("Choose an option: ");
        io::stdout().flush().unwrap();

        let mut choice = String::new();
        io::stdin().read_line(&mut choice).unwrap();
        let choice = choice.trim();

        match choice {
            "1" => {
                print!("Enter string to encode: ");
                io::stdout().flush().unwrap();
                let mut input = String::new();
                io::stdin().read_line(&mut input).unwrap();
                let symbolic = SymbolicEncoder::encode(input.trim().as_bytes());
                let runes = SymbolicEncoder::encode_as_runes(input.trim().as_bytes());
                println!("Symbolic encoded output (hex): {}", hex::encode(&symbolic));
                println!("Symbolic encoded output (runes): {}", runes);
                think_pad.log("USER", &format!("Encoded string '{}'. Output: {}", input.trim(), hex::encode(&symbolic)));
                last_symbolic = Some(symbolic);
            }
            "2" => {
                print!("Enter file path to encode: ");
                io::stdout().flush().unwrap();
                let mut path = String::new();
                io::stdin().read_line(&mut path).unwrap();
                match SymbolicEncoder::encode_file(path.trim()) {
                    Ok(symbolic) => {
                        let runes = SymbolicEncoder::encode_as_runes(&symbolic);
                        println!("Symbolic encoded output (hex): {}", hex::encode(&symbolic));
                        println!("Symbolic encoded output (runes): {}", runes);
                        think_pad.log("USER", &format!("Encoded file '{}'. Output: {}", path.trim(), hex::encode(&symbolic)));
                        last_symbolic = Some(symbolic);
                    }
                    Err(e) => {
                        println!("Failed to read file: {}", e);
                        think_pad.log("ERROR", &format!("Failed to encode file '{}': {}", path.trim(), e));
                    }
                }
            }
            "3" => {
                if let Some(ref symbolic) = last_symbolic {
                    print!("Enter Redis key to store under: ");
                    io::stdout().flush().unwrap();
                    let mut key = String::new();
                    io::stdin().read_line(&mut key).unwrap();
                    let key = key.trim();
                    match redis_client.store_symbolic(key, symbolic) {
                        Ok(_) => {
                            println!("Stored symbolic output in Redis under key: {}", key);
                            think_pad.log("USER", &format!("Stored symbolic output in Redis under key: {}", key));
                            last_key = Some(key.to_string());
                        }
                        Err(e) => {
                            println!("Failed to store in Redis: {}", e);
                            think_pad.log("ERROR", &format!("Failed to store in Redis under key '{}': {}", key, e));
                        }
                    }
                } else {
                    println!("No symbolic output available. Encode something first.");
                    think_pad.log("ERROR", "Attempted to store symbolic output, but none was available.");
                }
            }
            "4" => {
                print!("Enter Redis key of symbolic file to execute: ");
                io::stdout().flush().unwrap();
                let mut key = String::new();
                io::stdin().read_line(&mut key).unwrap();
                let key = key.trim();
                match redis_client.get_symbolic(key) {
                    Ok(data) => {
                        println!("Executing symbolic sigil file from key: {}", key);
                        let start_marker = b"RESIGIL_SYMBOLIC_START";
                        let end_marker = b"RESIGIL_SYMBOLIC_END";
                        let start = data.windows(start_marker.len()).position(|w| w == start_marker);
                        let end = data.windows(end_marker.len()).position(|w| w == end_marker);
                        if let (Some(s), Some(e)) = (start, end) {
                            let content = &data[s + start_marker.len()..e];
                            let script_source = String::from_utf8_lossy(content);
                            let conn = redis_client.connection_mut();
                            use redis::Commands;
                            // 1. Load the script into RedisAI
                            let script_key = "working_script";
                            let function_name = "main";
                            let _: () = redis::cmd("AI.SCRIPTSET")
                                .arg(script_key)
                                .arg("CPU")
                                .arg("SOURCE")
                                .arg(&*script_source)
                                .query(conn)
                                .unwrap_or(());
                            // 2. Set the input tensor (example: FLOAT 1 VALUES 42)
                            let _: () = redis::cmd("AI.TENSORSET")
                                .arg("working_input")
                                .arg("FLOAT")
                                .arg("1")
                                .arg("VALUES")
                                .arg(42)
                                .query(conn)
                                .unwrap_or(());
                            // 3. Run the script
                            let _: () = redis::cmd("AI.SCRIPTRUN")
                                .arg(script_key)
                                .arg(function_name)
                                .arg("INPUTS")
                                .arg("working_input")
                                .arg("OUTPUTS")
                                .arg("working_output")
                                .query(conn)
                                .unwrap_or(());
                            // 4. Get the output tensor
                            let output: redis::Value = redis::cmd("AI.TENSORGET")
                                .arg("working_output")
                                .arg("VALUES")
                                .query(conn)
                                .unwrap_or(redis::Value::Nil);
                            println!("AI Execution Output: {:?}", output);
                            think_pad.log("AI", &format!("Executed symbolic file from key '{}'. AI output: {:?}", key, output));
                        } else {
                            println!("Could not decode symbolic content.");
                            think_pad.log("ERROR", &format!("Failed to decode symbolic content from key '{}'.", key));
                        }
                    }
                    Err(e) => {
                        println!("Failed to retrieve symbolic file: {}", e);
                        think_pad.log("ERROR", &format!("Failed to retrieve symbolic file from key '{}': {}", key, e));
                    }
                }

            },
            "5" => {
                think_pad.log("USER", "Viewed Think Pad log.");
                think_pad.show();
            },
            "6" => {
                think_pad.log("USER", "User exited the program.");
                println!("Exiting Resigil. Goodbye!");
                break;
            },
            _ => {
                println!("Invalid option. Please choose a number from 1 to 6.");
                think_pad.log("ERROR", &format!("Invalid menu option: {}", choice));
            },
        }
    }
}

fn execute_with_redisai(conn: &mut redis::Connection, content: &str) -> redis::RedisResult<String> {
    use redis::Commands;
    // Store symbolic content as a tensor (BLOB)
    let _: () = redis::cmd("AI.TENSORSET")
        .arg("input")
        .arg("STRING")
        .arg("1")
        .arg("VALUES")
        .arg(content)
        .query(conn)?;

    // Run a script named 'echo' with function 'forward' (must be loaded in RedisAI)
    let _: () = redis::cmd("AI.SCRIPTRUN")
        .arg("echo")
        .arg("forward")
        .arg("INPUTS")
        .arg(1)
        .arg("input")
        .arg("OUTPUTS")
        .arg(1)
        .arg("output")
        .query(conn)?;

    // Get the output tensor as STRING
    let output: String = redis::cmd("AI.TENSORGET")
        .arg("output")
        .arg("VALUES")
        .query(conn)?;

    Ok(output)
}