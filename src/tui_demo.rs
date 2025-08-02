use chrono::Local;
use shellexpand;
use base64::Engine;
use base64::engine::general_purpose;
mod symbolic_encoder;
use std::{fs::File, io::{BufRead, BufReader}, time::Duration, thread};
use tui::{backend::CrosstermBackend, Terminal, widgets::{Block, Borders, Paragraph}, layout::{Layout, Constraint, Direction}, text::{Spans, Span}, style::*};
use crossterm::{event::{self, Event, KeyCode}, execute, terminal::{enable_raw_mode, disable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen}};
use redis::Commands;
use std::path::Path;

// Helper to narrate to Redis think_pad key (now top-level)
fn narrate_redis(msg: &str) {
    let timestamped = format!("[{}] {}", Local::now().format("%Y-%m-%d %H:%M:%S"), msg);
    // Write to Redis
    if let Ok(client) = redis::Client::open("redis://127.0.0.1:6380/") {
        if let Ok(mut con) = client.get_connection() {
            let _: Result<(), _> = redis::cmd("SET").arg("think_pad").arg(&timestamped).query(&mut con);
        }
    }
    // Also append to think_pad.log for live TUI updates
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open("think_pad.log") {
        use std::io::Write;
        let _ = writeln!(file, "{}", timestamped);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut think_pad_paused = false;
    let mut think_pad_offset: usize = 0;
    let mut think_pad_total: usize = 0;
    
    // Improved language detection
    fn detect_language(filename: &str) -> String {
        let ext = Path::new(filename)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let lang = match ext.as_str() {
            "py" => "python",
            "js" => "javascript",
            "ts" => "typescript",
            "rs" => "rust",
            "cpp" | "cc" | "cxx" => "cpp",
            "c" => "c",
            "java" => "java",
            "go" => "go",
            "rb" => "ruby",
            "sh" => "shell",
            "lua" => "lua",
            "php" => "php",
            "pl" => "perl",
            "swift" => "swift",
            "kt" => "kotlin",
            "scala" => "scala",
            "r" => "r",
            "jl" => "julia",
            "hs" => "haskell",
            "cs" => "csharp",
            _ => "",
        };
        if !lang.is_empty() {
            return lang.to_string();
        }
        // Try to read shebang if extension is unknown
        if let Ok(file) = std::fs::File::open(filename) {
            let mut reader = std::io::BufReader::new(file);
            let mut first_line = String::new();
            if reader.read_line(&mut first_line).is_ok() {
                if first_line.starts_with("#!") {
                    let lower = first_line.to_ascii_lowercase();
                    if lower.contains("python") {
                        return "python".to_string();
                    } else if lower.contains("node") || lower.contains("javascript") {
                        return "javascript".to_string();
                    } else if lower.contains("bash") || lower.contains("sh") {
                        return "shell".to_string();
                    } else if lower.contains("ruby") {
                        return "ruby".to_string();
                    } else if lower.contains("perl") {
                        return "perl".to_string();
                    } else if lower.contains("lua") {
                        return "lua".to_string();
                    }
                }
            }
        }
        "unknown".to_string()
    }

    narrate_redis("[SYSTEM] Starting Resigil CLI and initializing terminal...");
    
    // Start AI Thought Narrator thread
    let ai_thoughts = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let ai_thoughts_flag = ai_thoughts.clone();
    std::thread::spawn(move || {
        use std::time::Instant;
        let mut last = Instant::now();
        let mut tick = 0;
        while ai_thoughts_flag.load(std::sync::atomic::Ordering::Relaxed) {
            if last.elapsed().as_secs() >= 10 {
                tick += 1;
                // Real-time RedisAI/system status
                let mut status_msgs = Vec::new();
                // RedisAI health check
                match redis::Client::open("redis://127.0.0.1:6380/") {
                    Ok(client) => {
                        match client.get_connection() {
                            Ok(mut con) => {
                                // Count keys
                                let key_count: usize = match redis::cmd("DBSIZE").query(&mut con) {
                                    Ok(count) => count,
                                    Err(_) => 0,
                                };
                                status_msgs.push(format!("[AI] RedisAI is online. Key count: {}", key_count));
                                // List loaded scripts
                                let scripts: Result<Vec<String>, _> = redis::cmd("AI.SCRIPTS").query(&mut con);
                                match scripts {
                                    Ok(list) => status_msgs.push(format!("[AI] Loaded scripts: {}", list.join(", "))),
                                    Err(_) => status_msgs.push("[AI] Could not list loaded scripts (AI.SCRIPTS not supported)".to_string()),
                                }
                            },
                            Err(_) => status_msgs.push("[AI] RedisAI connection error!".to_string()),
                        }
                    },
                    Err(_) => status_msgs.push("[AI] RedisAI not reachable on port 6380!".to_string()),
                }
                // Add a rotating AI/system thought
                let msg = match tick % 6 {
                    0 => "[AI] Dreaming in tensors...".to_string(),
                    1 => "[AI] Monitoring RedisAI health...".to_string(),
                    2 => "[AI] Predicting next user action...".to_string(),
                    3 => "[AI] Current system time: ".to_owned() + &chrono::Local::now().format("%H:%M:%S").to_string(),
                    4 => "[TIP] Use Up/Down to navigate, Enter to select, q to quit.".to_string(),
                    5 => "[TIP] You can tail think_pad.log in another terminal for live narration.".to_string(),
                    _ => "[AI] Awaiting next symbolic event...".to_string(),
                };
                status_msgs.push(msg.to_string());
                for m in status_msgs { narrate_redis(&m); }
                last = Instant::now();
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });

    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let menu_items = vec![
        "Demo Mode",
        "Encode String",
        "Encode File",
        "Decode String",
        "Decode File",
        "Store in Redis",
        "Execute from Redis",
        "Exit"
    ];
    let mut selected = 0;
    let mut input_mode = false;
    let mut input_string = String::new();
    let mut file_input_mode = false;
    let mut file_path = String::new();
    let mut decode_string_mode = false;
    let mut decode_string_input = String::new();
    let mut decode_file_mode = false;
    let mut decode_file_path = String::new();
    let mut redis_key_input_mode = false;
    let mut redis_key = String::new();
    let mut exec_key_input_mode = false;
    let mut exec_key = String::new();
    let mut encode_result: Option<(String, String)> = None;
    let mut decode_result: Option<String> = None;
    let mut file_error: Option<String> = None;
    let mut redis_result: Option<Result<String, String>> = None;
    let mut exec_result: Option<Result<String, String>> = None;
    let mut last_encoded: Option<Vec<u8>> = None;
    let mut think_pad_lines = Vec::new();
    let mut demo_mode = false;
    let mut demo_step = 0;

    // Create demo files if they don't exist
    if !Path::new("demo.txt").exists() {
        std::fs::write("demo.txt", "print('Hello from demo file!')\n")?;
    }
    if !Path::new("demo_encoded.txt").exists() {
        let sigil_bytes = wrap_as_sigil_script("print('Hello from encoded demo file!')");
        std::fs::write("demo_encoded.txt", resigil_encode(&sigil_bytes))?;
    }

    loop {
        if let Ok(file) = File::open("think_pad.log") {
            let lines: Vec<_> = BufReader::new(file).lines().filter_map(Result::ok).collect();
            think_pad_total = lines.len();
            if think_pad_paused || think_pad_offset > 0 {
                // Show a window of 20 lines
                let start = if think_pad_total > 20 + think_pad_offset {
                    think_pad_total - 20 - think_pad_offset
                } else { 0 };
                let end = if think_pad_total > think_pad_offset {
                    think_pad_total - think_pad_offset
                } else { think_pad_total };
                think_pad_lines = lines[start..end].to_vec();
            } else {
                let len = lines.len();
                think_pad_lines = if len > 20 { lines[len-20..].to_vec() } else { lines };
            }
        }

        // Narrate menu redraw
        narrate_redis("[UI] Redrawing menu and Think Pad display.");

        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Percentage(65),
                    Constraint::Percentage(35),
                ])
                .split(f.size());

            let mut menu: Vec<Spans> = Vec::new();
            if demo_mode {
                menu.push(Spans::from(vec![Span::styled(
                    "Demo Mode: Automated walkthrough in progress...",
                    Style::default().fg(Color::Magenta).bg(Color::Yellow).add_modifier(Modifier::BOLD | Modifier::ITALIC),
                )]));
                if demo_step <= 5 {
                    menu.push(Spans::from(vec![Span::styled(
                        format!("Step {} of 6", demo_step + 1),
                        Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                    )]));
                } else {
                    menu.push(Spans::from(vec![Span::styled(
                        "Demo complete!",
                        Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                    )]));
                }
                
                // Show demo results/progress
                match demo_step {
                    0 => menu.push(Spans::from(vec![Span::styled("Encoding string 'Hello, Resigil!'...", Style::default().fg(Color::Cyan))])),
                    1 => menu.push(Spans::from(vec![Span::styled("Encoding file 'demo.txt'...", Style::default().fg(Color::Cyan))])),
                    2 => menu.push(Spans::from(vec![Span::styled("Decoding previous symbolic hex...", Style::default().fg(Color::Cyan))])),
                    3 => menu.push(Spans::from(vec![Span::styled("Decoding file 'demo_encoded.txt'...", Style::default().fg(Color::Cyan))])),
                    4 => menu.push(Spans::from(vec![Span::styled("Storing last encoded data in Redis under key 'demo_key'...", Style::default().fg(Color::Cyan))])),
                    5 => menu.push(Spans::from(vec![Span::styled("Executing sigil from Redis key 'demo_key' using RedisAI...", Style::default().fg(Color::Cyan))])),
                    _ => menu.push(Spans::from(vec![Span::styled("Demo complete! Press any key to exit demo mode.", Style::default().fg(Color::Green))])),
                }
                
                if let Some((ref hex, ref runes)) = encode_result {
                    menu.push(Spans::from(vec![Span::styled("Symbolic encoded output:", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))]));
                    menu.push(Spans::from(vec![Span::raw(format!("hex:   {}", hex))]));
                    menu.push(Spans::from(vec![Span::raw(format!("runes: {}", runes))]));
                }
                if let Some(ref result) = decode_result {
                    menu.push(Spans::from(vec![Span::styled("Decoded output:", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))]));
                    menu.push(Spans::from(vec![Span::raw(result)]));
                }
                if let Some(ref err) = file_error {
                    menu.push(Spans::from(vec![Span::styled("File encoding error:", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))]));
                    menu.push(Spans::from(vec![Span::raw(err)]));
                }
                if let Some(Ok(ref msg)) = redis_result {
                    menu.push(Spans::from(vec![Span::styled(format!("[Redis] {}", msg), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))]));
                }
                if let Some(Err(ref err)) = redis_result {
                    menu.push(Spans::from(vec![Span::styled(format!("[Redis] {}", err), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))]));
                }
                if let Some(Ok(ref msg)) = exec_result {
                    menu.push(Spans::from(vec![Span::styled(format!("[RedisAI] {}", msg), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))]));
                }
                if let Some(Err(ref err)) = exec_result {
                    menu.push(Spans::from(vec![Span::styled(format!("[RedisAI] {}", err), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))]));
                }
                
                // Add key command help bar
                menu.push(Spans::from(vec![Span::raw("")]));
                menu.push(Spans::from(vec![Span::styled(
                    "Key Commands: < Rewind   > Pause/Resume   $ Quit",
                    Style::default().fg(Color::White).bg(Color::DarkGray).add_modifier(Modifier::BOLD)
                )]));
            } else if input_mode && selected == 1 {
                menu.push(Spans::from(vec![Span::styled(
                    "Enter string to encode (press Enter to finish):",
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(&input_string)]));
            } else if file_input_mode && selected == 2 {
                menu.push(Spans::from(vec![Span::styled(
                    "Enter file path to encode (press Enter to finish):",
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(&file_path)]));
            } else if decode_string_mode && selected == 3 {
                menu.push(Spans::from(vec![Span::styled(
                    "Enter encoded string to decode (press Enter to finish):",
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(&decode_string_input)]));
            } else if decode_file_mode && selected == 4 {
                menu.push(Spans::from(vec![Span::styled(
                    "Enter file path to decode (press Enter to finish):",
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(&decode_file_path)]));
            } else if redis_key_input_mode && selected == 5 {
                menu.push(Spans::from(vec![Span::styled(
                    "Enter Redis key to store under (press Enter to finish):",
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(&redis_key)]));
            } else if exec_key_input_mode && selected == 6 {
                menu.push(Spans::from(vec![Span::styled(
                    "Enter Redis key of symbolic file to execute (press Enter to finish):",
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(&exec_key)]));
            } else if let Some(Ok(ref msg)) = redis_result {
                menu.push(Spans::from(vec![Span::styled(
                    msg,
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::styled("(Press any key to return to menu)", Style::default().fg(Color::DarkGray))]));
            } else if let Some(Err(ref err)) = redis_result {
                menu.push(Spans::from(vec![Span::styled(
                    err,
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::styled("(Press any key to return to menu)", Style::default().fg(Color::DarkGray))]));
            } else if let Some(Ok(ref msg)) = exec_result {
                menu.push(Spans::from(vec![Span::styled(
                    msg,
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::styled("(Press any key to return to menu)", Style::default().fg(Color::DarkGray))]));
            } else if let Some(Err(ref err)) = exec_result {
                menu.push(Spans::from(vec![Span::styled(
                    err,
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::styled("(Press any key to return to menu)", Style::default().fg(Color::DarkGray))]));
            } else if let Some((ref hex, ref runes)) = encode_result {
                menu.push(Spans::from(vec![Span::styled(
                    "Symbolic encoded output:",
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(format!("hex:   {}", hex))]));
                menu.push(Spans::from(vec![Span::raw(format!("runes: {}", runes))]));
                menu.push(Spans::from(vec![Span::styled("(Press any key to return to menu)", Style::default().fg(Color::DarkGray))]));
            } else if let Some(ref result) = decode_result {
                menu.push(Spans::from(vec![Span::styled(
                    "Decoded output:",
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(result)]));
                menu.push(Spans::from(vec![Span::styled("(Press any key to return to menu)", Style::default().fg(Color::DarkGray))]));
            } else if let Some(ref err) = file_error {
                menu.push(Spans::from(vec![Span::styled(
                    "File encoding error:",
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                )]));
                menu.push(Spans::from(vec![Span::raw(err)]));
                menu.push(Spans::from(vec![Span::styled("(Press any key to return to menu)", Style::default().fg(Color::DarkGray))]));
            } else {
                menu = menu_items.iter().enumerate().map(|(i, item)| {
                    if i == selected {
                        // Subtle animation: alternate cyan/blue background
                        let bg = if (chrono::Local::now().timestamp_millis() / 500) % 2 == 0 {
                            Color::Cyan
                        } else {
                            Color::Blue
                        };
                        Spans::from(vec![Span::styled(
                            format!(" > {} <", item),
                            Style::default().fg(Color::Black).bg(bg).add_modifier(Modifier::BOLD),
                        )])
                    } else {
                        Spans::from(vec![Span::raw(format!("   {}", item))])
                    }
                }).collect();
            }
            
            let menu_paragraph = Paragraph::new(menu)
                .block(Block::default().title(" Resigil CLI ").borders(Borders::ALL).border_style(Style::default().fg(Color::Cyan)))
                .wrap(tui::widgets::Wrap { trim: false });
            f.render_widget(menu_paragraph, chunks[0]);

            // Think Pad Narrator panel
            let mut think_pad_spans: Vec<Spans> = think_pad_lines.iter().map(|line| {
                let style = if line.contains("[ERROR]") || line.contains("File encoding error") || line.contains("Redis error") {
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
                } else if line.contains("[AI]") {
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::ITALIC)
                } else if line.contains("[TIP]") {
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::ITALIC)
                } else if line.contains("[USER]") {
                    Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)
                } else if line.contains("[UI]") {
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
                } else if line.contains("[Info]") {
                    Style::default().fg(Color::Green).add_modifier(Modifier::ITALIC)
                } else if line.contains("Execution Output") {
                    Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Gray)
                };
                Spans::from(vec![Span::styled(line, style)])
            }).collect();
            
            // Handle paused/rewind state
            let status_msg = if think_pad_paused {
                Some((
                    "[Think Pad Paused] Press 'p' to resume. Use 'r'/'f' to rewind/forward.".to_string(),
                    Style::default().fg(Color::Yellow).bg(Color::DarkGray).add_modifier(Modifier::BOLD | Modifier::ITALIC)
                ))
            } else if think_pad_offset > 0 {
                Some((
                    format!("[Think Pad Rewind] Viewing older logs (offset {}). Press 'f' to fast-forward, 'p' to resume live.", think_pad_offset),
                    Style::default().fg(Color::Cyan).bg(Color::DarkGray).add_modifier(Modifier::BOLD | Modifier::ITALIC)
                ))
            } else {
                None
            };

            if let Some((msg, style)) = status_msg {
                // Only narrate rewind messages to avoid spamming
                if think_pad_offset > 0 {
                    narrate_redis(&msg);
                }
                think_pad_spans.insert(0, Spans::from(vec![Span::styled(msg.clone(), style)]));
            }
            
            let think_pad_block = Paragraph::new(think_pad_spans)
                .block(Block::default().title(" Think Pad Narrator ").borders(Borders::ALL).border_style(Style::default().fg(Color::Yellow)))
                .wrap(tui::widgets::Wrap { trim: false });
            f.render_widget(think_pad_block, chunks[1]);
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                narrate_redis(&format!("[USER] Key pressed: {:?}", key.code));
                // Think Pad controls
                match key.code {
                    KeyCode::Char('<') => {
                        if think_pad_total > 20 + think_pad_offset {
                            think_pad_offset += 5;
                            think_pad_paused = true;
                            narrate_redis(&format!("[UI][Redis] Think Pad rewind: offset {}.", think_pad_offset));
                        }
                        continue;
                    },
                    KeyCode::Char('>') => {
                        think_pad_paused = !think_pad_paused;
                        if !think_pad_paused { think_pad_offset = 0; }
                        narrate_redis(if think_pad_paused { "[UI][Redis] Think Pad paused." } else { "[UI][Redis] Think Pad resumed." });
                        continue;
                    },
                    KeyCode::Char('$') => {
                        narrate_redis("[USER][Redis] Quit requested. Exiting CLI.");
                        break;
                    },
                    _ => {}
                }

                if demo_mode {
                    match demo_step {
                        0 => {
                            narrate_redis("[DEMO][Redis] Step 1: Encoding string 'Hello, Resigil!'");
                            let sigil_bytes = wrap_as_sigil_script("print('Hello from demo!')");
                            let symbolic = resigil_encode(&sigil_bytes);
                            let runes = resigil_encode_runes(&sigil_bytes);
                            encode_result = Some((symbolic.clone(), runes.clone()));
                            last_encoded = Some(sigil_bytes);
                            thread::sleep(Duration::from_millis(1200));
                            demo_step += 1;
                        },
                        1 => {
                            narrate_redis("[DEMO][Redis] Step 2: Encoding file 'demo.txt'");
                            let path = "demo.txt";
                            if std::path::Path::new(path).exists() {
                                match symbolic_encoder::SymbolicEncoder::encode_file(path) {
                                    Ok(bytes) => {
                                        let symbolic = resigil_encode(&bytes);
                                        let runes = resigil_encode_runes(&bytes);
                                        encode_result = Some((symbolic, runes));
                                        last_encoded = Some(bytes);
                                    },
                                    Err(e) => {
                                        file_error = Some(format!("File encoding error: {}", e));
                                    }
                                }
                            } else {
                                file_error = Some("Demo file 'demo.txt' not found. Skipping.".to_string());
                            }
                            thread::sleep(Duration::from_millis(1200));
                            demo_step += 1;
                        },
                        2 => {
                            narrate_redis("[DEMO][Redis] Step 3: Decoding string (previous symbolic hex)");
                            if let Some((ref hex, _)) = encode_result {
                                if let Ok(bytes) = hex::decode(hex) {
                                    if let Ok(s) = String::from_utf8(bytes.clone()) {
                                        decode_result = Some(format!("[hex] {}", s));
                                    } else {
                                        decode_result = Some("[hex] (binary data, not UTF-8)".to_string());
                                    }
                                }
                            }
                            thread::sleep(Duration::from_millis(1200));
                            demo_step += 1;
                        },
                        3 => {
                            narrate_redis("[DEMO][Redis] Step 4: Decoding file 'demo_encoded.txt'");
                            let path = "demo_encoded.txt";
                            if std::path::Path::new(path).exists() {
                                match std::fs::read_to_string(path) {
                                    Ok(contents) => {
                                        let input = contents.trim();
                                        if let Ok(bytes) = hex::decode(input) {
                                            if let Ok(s) = String::from_utf8(bytes.clone()) {
                                                decode_result = Some(format!("[hex] {}", s));
                                            } else {
                                                decode_result = Some("[hex] (binary data, not UTF-8)".to_string());
                                            }
                                        }
                                    },
                                    Err(e) => {
                                        decode_result = Some(format!("Demo file decode error: {}", e));
                                    }
                                }
                            } else {
                                decode_result = Some("Demo file 'demo_encoded.txt' not found. Skipping.".to_string());
                            }
                            thread::sleep(Duration::from_millis(1200));
                            demo_step += 1;
                        },
                        4 => {
                            narrate_redis("[DEMO][Redis] Step 5: Storing last encoded data in Redis under key 'demo_key'");
                            if let Some(ref data) = last_encoded {
                                match resigil_store_redis("demo_key", data) {
                                    Ok(_) => {
                                        redis_result = Some(Ok("Stored under key: demo_key".to_string()));
                                    },
                                    Err(e) => {
                                        redis_result = Some(Err(format!("Redis error: {}", e)));
                                    },
                                }
                            } else {
                                redis_result = Some(Err("No data to store".to_string()));
                            }
                            thread::sleep(Duration::from_millis(1200));
                            demo_step += 1;
                        },
                        5 => {
                            narrate_redis("[DEMO][RedisAI] Step 6: Executing sigil from Redis key 'demo_key' using RedisAI");
                            exec_result = Some(resigil_execute_sigil("demo_key"));
                            thread::sleep(Duration::from_millis(1200));
                            demo_step += 1;
                        },
                        _ => {
                            // Demo complete - exit demo mode on any key
                            demo_mode = false;
                        }
                    }
                } else if input_mode && selected == 1 {
                    narrate_redis("[TIP] You can encode any string. Press Enter to finish, or Esc to cancel.");
                    match key.code {
                        KeyCode::Enter => {
                            let sigil_bytes = wrap_as_sigil_script(input_string.trim());
                            let symbolic = resigil_encode(&sigil_bytes);
                            let runes = resigil_encode_runes(&sigil_bytes);
                            encode_result = Some((symbolic, runes));
                            last_encoded = Some(sigil_bytes);
                            input_mode = false;
                            narrate_redis(&format!("User encoded string: '{}'.", input_string.trim()));
                        }
                        KeyCode::Char(c) => input_string.push(c),
                        KeyCode::Backspace => { input_string.pop(); }
                        KeyCode::Esc => {
                            input_mode = false;
                            input_string.clear();
                        }
                        _ => {}
                    }
                } else if file_input_mode && selected == 2 {
                    narrate_redis(&format!("[INPUT] File path input mode. Current: '{}'.", file_path));
                    narrate_redis("[TIP] Enter a valid file path. Use ~ for home directory. Press Enter to encode, or Esc to cancel.");
                    match key.code {
                        KeyCode::Enter => {
                            // Check if file exists
                            let expanded_path = shellexpand::tilde(&file_path).to_string();
                            if !std::path::Path::new(&expanded_path).exists() {
                                file_error = Some(format!("File not found: {}. Would you like to create it? (y/n)", expanded_path));
                                file_input_mode = false;
                                narrate_redis(&format!("File not found: {}. Suggestion: Create file? (y/n)", expanded_path));
                            } else {
                                // File exists, proceed with encoding
                                match symbolic_encoder::SymbolicEncoder::encode_file(&expanded_path) {
                                    Ok(bytes) => {
                                        let symbolic = resigil_encode(&bytes);
                                        let runes = resigil_encode_runes(&bytes);
                                        encode_result = Some((symbolic, runes));
                                        last_encoded = Some(bytes);
                                        narrate_redis(&format!("Encoded file: {}", expanded_path));
                                    },
                                    Err(e) => {
                                        file_error = Some(format!("File encoding error: {}", e));
                                        narrate_redis(&format!("File encoding error: {}", e));
                                    }
                                }
                                file_input_mode = false;
                            }
                        }
                        KeyCode::Char(c) => file_path.push(c),
                        KeyCode::Backspace => { file_path.pop(); }
                        KeyCode::Esc => {
                            file_input_mode = false;
                            file_path.clear();
                        }
                        _ => {}
                    }
                } else if decode_string_mode && selected == 3 {
                    narrate_redis(&format!("[INPUT] Decode string mode. Current: '{}'.", decode_string_input));
                    narrate_redis("[TIP] Paste any encoded string. Press Enter to decode, or Esc to cancel.");
                    match key.code {
                        KeyCode::Enter => {
                            let input = decode_string_input.trim();
                            // Try hex
                            let decode_result_val = if let Ok(bytes) = hex::decode(input) {
                                if let Ok(s) = String::from_utf8(bytes.clone()) {
                                    Some(format!("[hex] {}", s))
                                } else {
                                    Some("[hex] (binary data, not UTF-8)".to_string())
                                }
                            } else if let Ok(bytes) = general_purpose::STANDARD.decode(input) {
                                if let Ok(s) = String::from_utf8(bytes.clone()) {
                                    Some(format!("[base64] {}", s))
                                } else {
                                    Some("[base64] (binary data, not UTF-8)".to_string())
                                }
                            } else {
                                Some("Could not decode input. Try hex, base64, or runes (runes decoding not implemented).".to_string())
                            };
                            decode_result = decode_result_val;
                            decode_string_mode = false;
                            narrate_redis(&format!("Decoded string: {}", decode_result.as_ref().unwrap_or(&"(none)".to_string())));
                        }
                        KeyCode::Char(c) => decode_string_input.push(c),
                        KeyCode::Backspace => { decode_string_input.pop(); }
                        KeyCode::Esc => {
                            decode_string_mode = false;
                            decode_string_input.clear();
                        }
                        _ => {}
                    }
                } else if decode_file_mode && selected == 4 {
                    narrate_redis(&format!("[INPUT] Decode file mode. Current: '{}'.", decode_file_path));
                    narrate_redis("[TIP] Enter a file path containing encoded data. Press Enter to decode, or Esc to cancel.");
                    match key.code {
                        KeyCode::Enter => {
                            let path = decode_file_path.trim();
                            if !std::path::Path::new(path).exists() {
                                decode_result = Some(format!("File not found: {}", path));
                                decode_file_mode = false;
                                narrate_redis(&format!("File decode error: File not found: {}", path));
                            } else {
                                match std::fs::read_to_string(path) {
                                    Ok(contents) => {
                                        let input = contents.trim();
                                        let mut result = None;
                                        if let Ok(bytes) = hex::decode(input) {
                                            if let Ok(s) = String::from_utf8(bytes.clone()) {
                                                result = Some(format!("[hex] {}", s));
                                            } else {
                                                result = Some(format!("[hex] (binary data, not UTF-8)"));
                                            }
                                        } else if let Ok(bytes) = general_purpose::STANDARD.decode(input) {
                                            if let Ok(s) = String::from_utf8(bytes.clone()) {
                                                result = Some(format!("[base64] {}", s));
                                            } else {
                                                result = Some(format!("[base64] (binary data, not UTF-8)"));
                                            }
                                        } else {
                                            result = Some("Could not decode file contents. Try hex, base64, or runes (runes decoding not implemented).".to_string());
                                        }
                                        decode_result = result;
                                        decode_file_mode = false;
                                        narrate_redis(&format!("Decoded file '{}': {}", path, decode_result.as_ref().unwrap_or(&"(none)".to_string())));
                                    }
                                    Err(e) => {
                                        decode_result = Some(format!("File read error: {}", e));
                                        decode_file_mode = false;
                                        narrate_redis(&format!("File decode error: {}", e));
                                    }
                                }
                            }
                        }
                        KeyCode::Char(c) => decode_file_path.push(c),
                        KeyCode::Backspace => { decode_file_path.pop(); }
                        KeyCode::Esc => {
                            decode_file_mode = false;
                            decode_file_path.clear();
                        }
                        _ => {}
                    }
                } else if redis_key_input_mode && selected == 5 {
                    narrate_redis(&format!("[INPUT] Redis key input mode. Current: '{}'.", redis_key));
                    narrate_redis("[TIP] Enter a key to store the encoded data. Press Enter to store, or Esc to cancel.");
                    match key.code {
                        KeyCode::Enter => {
                            if let Some((ref hex, _)) = encode_result {
                                // Store the hex-encoded data
                                let client = redis::Client::open("redis://127.0.0.1:6380/")
                                    .map_err(|e| format!("Redis error: {}", e))?;
                                let mut con = client.get_connection()
                                    .map_err(|e| format!("Redis error: {}", e))?;
                                let _: () = redis::cmd("SET")
                                    .arg(redis_key.trim())
                                    .arg(&**hex)
                                    .query(&mut con)
                                    .map_err(|e| format!("Redis error: {}", e))?;
                                redis_result = Some(Ok(format!("Stored under key: {}", redis_key.trim())));
                                narrate_redis(&format!("Stored encoded data under key: {}", redis_key.trim()));
                            } else {
                                redis_result = Some(Err("No encoded data to store.".to_string()));
                            }
                            redis_key_input_mode = false;
                        }
                        KeyCode::Char(c) => redis_key.push(c),
                        KeyCode::Backspace => { redis_key.pop(); }
                        KeyCode::Esc => {
                            redis_key_input_mode = false;
                            redis_key.clear();
                        }
                        _ => {}
                    }
                } else if exec_key_input_mode && selected == 6 {
                    narrate_redis(&format!("[INPUT] Execute key input mode. Current: '{}'.", exec_key));
                    narrate_redis("[TIP] Enter the key of the symbolic file to execute. Press Enter to execute, or Esc to cancel.");
                    match key.code {
                        KeyCode::Enter => {
                            exec_result = Some(resigil_execute_sigil(&exec_key));
                            exec_key_input_mode = false;
                        }
                        KeyCode::Char(c) => exec_key.push(c),
                        KeyCode::Backspace => { exec_key.pop(); }
                        KeyCode::Esc => {
                            exec_key_input_mode = false;
                            exec_key.clear();
                        }
                        _ => {}
                    }
                } else if encode_result.is_some() || decode_result.is_some() || file_error.is_some() || redis_result.is_some() || exec_result.is_some() {
                    narrate_redis("[UI] Clearing result/error state and returning to menu.");
                    narrate_redis("[TIP] Use Up/Down to navigate the menu. Press Enter to select, or q to quit.");
                    encode_result = None;
                    decode_result = None;
                    file_error = None;
                    redis_result = None;
                    exec_result = None;
                } else {
                    match key.code {
                        KeyCode::Char('q') => {
                            narrate_redis("[USER] Quit requested. Exiting CLI.");
                            break;
                        },
                        KeyCode::Up => {
                            if selected > 0 { selected -= 1; }
                            narrate_redis(&format!("[UI] Moved menu selection up. Now at: {}", menu_items[selected]));
                        }
                        KeyCode::Down => {
                            if selected < menu_items.len() - 1 { selected += 1; }
                            narrate_redis(&format!("[UI] Moved menu selection down. Now at: {}", menu_items[selected]));
                        }
                        KeyCode::Enter => {
                            narrate_redis(&format!("[USER] Enter pressed. Selected menu item: {}", menu_items[selected]));
                            match selected {
                                0 => { demo_mode = true; demo_step = 0; narrate_redis("[DEMO] Starting demo mode..."); }
                                1 => { input_mode = true; input_string.clear(); narrate_redis("[UI] Entering string input mode."); }
                                2 => { file_input_mode = true; file_path.clear(); narrate_redis("[UI] Entering file path input mode."); }
                                3 => { decode_string_mode = true; decode_string_input.clear(); narrate_redis("[UI] Entering decode string mode."); }
                                4 => { decode_file_mode = true; decode_file_path.clear(); narrate_redis("[UI] Entering decode file mode."); }
                                5 => { redis_key_input_mode = true; redis_key.clear(); narrate_redis("[UI] Entering Redis key input mode."); }
                                6 => { exec_key_input_mode = true; exec_key.clear(); narrate_redis("[UI] Entering execute key input mode."); }
                                7 => { narrate_redis("[USER] Exit selected. Shutting down CLI."); break; }
                                _ => {}
                            }
                        },
                        _ => {}
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(50));
    }

    disable_raw_mode()?;
    narrate_redis("[SYSTEM] Shutting down Resigil CLI and restoring terminal...");
    ai_thoughts.store(false, std::sync::atomic::Ordering::Relaxed); // Stop AI thread
    execute!(std::io::stdout(), LeaveAlternateScreen)?;
    Ok(())
}

// Helper functions
fn wrap_as_sigil_script(script: &str) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend(b"RESIGIL_SYMBOLIC_START");
    v.extend(script.as_bytes());
    v.extend(b"RESIGIL_SYMBOLIC_END");
    v
}

fn resigil_encode(input: &[u8]) -> String {
    hex::encode(symbolic_encoder::SymbolicEncoder::encode(input))
}

fn resigil_encode_runes(input: &[u8]) -> String {
    symbolic_encoder::SymbolicEncoder::encode_as_runes(input)
}

fn resigil_store_redis(key: &str, data: &[u8]) -> Result<(), String> {
    let client = redis::Client::open("redis://127.0.0.1:6380/")
        .map_err(|e| format!("Redis error: {}", e))?;
    let mut con = client.get_connection()
        .map_err(|e| format!("Redis error: {}", e))?;
    con.set(key, data)
        .map_err(|e| format!("Redis error: {}", e))
}

fn resigil_execute_sigil(key: &str) -> Result<String, String> {
    let client = redis::Client::open("redis://127.0.0.1:6380/")
        .map_err(|e| format!("Redis error: {}", e))?;
    let mut con = client.get_connection()
        .map_err(|e| format!("Redis error: {}", e))?;
    let data: Vec<u8> = con.get(key)
        .map_err(|e| format!("Redis error: {}", e))?;

    // Expect format: [lang]\nRESIGIL_SYMBOLIC_START...RESIGIL_SYMBOLIC_END
    let mut parts = data.splitn(2, |&b| b == b'\n');
    let lang_bytes = parts.next().unwrap_or(&[]);
    let rest = parts.next().unwrap_or(&[]);
    let lang = String::from_utf8_lossy(lang_bytes).trim().to_ascii_lowercase();

    let start_marker = b"RESIGIL_SYMBOLIC_START";
    let end_marker = b"RESIGIL_SYMBOLIC_END";
    let start = rest.windows(start_marker.len()).position(|w| w == start_marker);
    let end = rest.windows(end_marker.len()).position(|w| w == end_marker);

    if let (Some(s), Some(e)) = (start, end) {
        let content = &rest[s + start_marker.len()..e];
        let script_source = String::from_utf8_lossy(content);

        // Narrate detected language and key
        narrate_redis(&format!("Attempting execution: key='{}', detected_language='{}'", key, lang));

        match lang.as_str() {
            "python" => {
                let _: () = redis::cmd("AI.SCRIPTSET")
                    .arg("working_script")
                    .arg("CPU")
                    .arg("SOURCE")
                    .arg(&*script_source)
                    .query(&mut con)
                    .map_err(|e| format!("RedisAI error: {}", e))?;

                let _: () = redis::cmd("AI.TENSORSET")
                    .arg("working_input")
                    .arg("FLOAT")
                    .arg("1")
                    .arg("VALUES")
                    .arg(42)
                    .query(&mut con)
                    .map_err(|e| format!("RedisAI error: {}", e))?;

                let _: () = redis::cmd("AI.SCRIPTRUN")
                    .arg("working_script")
                    .arg("main")
                    .arg("INPUTS")
                    .arg("working_input")
                    .arg("OUTPUTS")
                    .arg("working_output")
                    .query(&mut con)
                    .map_err(|e| format!("RedisAI error: {}", e))?;

                let output: redis::Value = redis::cmd("AI.TENSORGET")
                    .arg("working_output")
                    .arg("VALUES")
                    .query(&mut con)
                    .map_err(|e| format!("RedisAI error: {}", e))?;

                Ok(format!("Execution Output: {:?}", output))
            },
            // Add more language handlers here as RedisAI supports them
            "unknown" => Err(format!("Unknown language: '{}' cannot execute. Please add support for this language.", lang)),
            other => Err(format!("Language '{}' is not yet supported for execution.", other)),
        }
    } else {
        Err("Invalid symbolic format".into())
    }
}