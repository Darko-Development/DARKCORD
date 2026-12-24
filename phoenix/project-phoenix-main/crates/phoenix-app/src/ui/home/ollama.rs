use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct OllamaModel {
    pub name: String,
    pub size_label: String,
}

#[derive(Clone, Debug, Default)]
pub struct OllamaState {
    pub models: Vec<OllamaModel>,
    pub loading_models: bool,
    pub generating: bool,
    pub status: String,
    pub last_prompt: String,
    pub last_reply: String,
    pub last_model: String,
    pub last_error: String,
}

fn state_lock() -> &'static RwLock<OllamaState> {
    static STATE: OnceLock<RwLock<OllamaState>> = OnceLock::new();
    STATE.get_or_init(|| RwLock::new(OllamaState::default()))
}

pub fn snapshot() -> OllamaState {
    state_lock().read().map(|s| s.clone()).unwrap_or_default()
}

pub fn clear_chat() {
    if let Ok(mut s) = state_lock().write() {
        s.last_prompt.clear();
        s.last_reply.clear();
        s.last_model.clear();
        s.last_error.clear();
        s.status.clear();
    }
    let _ = std::fs::remove_file(phoenix_darkcord::darkcord_data_dir().join("darkcord_ai_last.json"));
}

fn parse_http_url(raw: &str) -> Result<(String, u16, String), String> {
    let trimmed = raw.trim().trim_end_matches('/');
    let without_scheme = if let Some(rest) = trimmed.strip_prefix("http://") {
        rest
    } else if trimmed.starts_with("https://") {
        return Err("Only http:// Ollama URLs are supported directly (use http://127.0.0.1:11434 or a local proxy).".to_string());
    } else {
        trimmed
    };
    let (host_port, base_path) = match without_scheme.find('/') {
        Some(idx) => (&without_scheme[..idx], &without_scheme[idx..]),
        None => (without_scheme, ""),
    };
    let (host, port) = if let Some(colon) = host_port.rfind(':') {
        let h = &host_port[..colon];
        let p = host_port[colon + 1..].parse::<u16>().unwrap_or(11434);
        (h.to_string(), p)
    } else {
        (host_port.to_string(), 11434)
    };
    if host.is_empty() {
        return Err("Ollama host is empty.".to_string());
    }
    Ok((host, port, base_path.to_string()))
}

fn decode_chunked(mut body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while !body.is_empty() {
        let Some(pos) = body.windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let len_line = std::str::from_utf8(&body[..pos]).unwrap_or("").trim();
        let hex = len_line.split(';').next().unwrap_or("").trim();
        let Ok(chunk_len) = usize::from_str_radix(hex, 16) else {
            break;
        };
        body = &body[pos + 2..];
        if chunk_len == 0 {
            break;
        }
        if body.len() < chunk_len {
            out.extend_from_slice(body);
            break;
        }
        out.extend_from_slice(&body[..chunk_len]);
        body = &body[chunk_len..];
        if body.starts_with(b"\r\n") {
            body = &body[2..];
        }
    }
    out
}

fn http_request(
    base_url: &str,
    method: &str,
    path: &str,
    body: Option<&str>,
    read_timeout_secs: u64,
) -> Result<(u16, String), String> {
    let (host, port, base_path) = parse_http_url(base_url)?;
    let addr = format!("{host}:{port}");
    let mut stream = TcpStream::connect(&addr)
        .map_err(|e| format!("Could not connect to Ollama at {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(read_timeout_secs)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let full_path = format!("{base_path}{path}");
    let body_bytes = body.unwrap_or("").as_bytes();
    let req = if body.is_some() {
        format!(
            "{method} {full_path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body_bytes.len()
        )
    } else {
        format!(
            "{method} {full_path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
        )
    };
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Failed sending request to Ollama: {e}"))?;
    if !body_bytes.is_empty() {
        stream
            .write_all(body_bytes)
            .map_err(|e| format!("Failed sending payload to Ollama: {e}"))?;
    }

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("Failed reading Ollama response: {e}"))?;

    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "Invalid HTTP response from Ollama.".to_string())?;
    let header_str = String::from_utf8_lossy(&raw[..split]).to_string();
    let raw_body = &raw[split + 4..];

    let status_code = header_str
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(0);

    let is_chunked = header_str
        .lines()
        .any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.to_ascii_lowercase().contains("chunked"));
    let decoded = if is_chunked {
        decode_chunked(raw_body)
    } else {
        raw_body.to_vec()
    };

    Ok((status_code, String::from_utf8_lossy(&decoded).to_string()))
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
    } else if bytes >= 1_000_000 {
        format!("{:.0} MB", bytes as f64 / 1_000_000.0)
    } else if bytes > 0 {
        format!("{bytes} B")
    } else {
        "custom".to_string()
    }
}

pub fn refresh_models_async(base_url: String) {
    if let Ok(mut s) = state_lock().write() {
        if s.loading_models {
            return;
        }
        s.loading_models = true;
        s.status = format!("Scanning {base_url}...");
        s.last_error.clear();
    }
    std::thread::spawn(move || {
        match http_request(&base_url, "GET", "/api/tags", None, 10) {
            Ok((200..=299, body)) => {
                let parsed: Result<Value, _> = serde_json::from_str(&body);
                match parsed {
                    Ok(v) => {
                        let models: Vec<OllamaModel> = v
                            .get("models")
                            .and_then(|m| m.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|item| {
                                        let name = item.get("name")?.as_str()?.to_string();
                                        let sz = item.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
                                        Some(OllamaModel {
                                            name,
                                            size_label: format_bytes(sz),
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        if let Ok(mut s) = state_lock().write() {
                            let count = models.len();
                            s.models = models;
                            s.loading_models = false;
                            s.status = format!("Found {count} Ollama model(s).");
                        }
                    }
                    Err(e) => {
                        if let Ok(mut s) = state_lock().write() {
                            s.loading_models = false;
                            s.last_error = format!("Invalid /api/tags JSON: {e}");
                            s.status = "Model scan failed.".to_string();
                        }
                    }
                }
            }
            Ok((code, body)) => {
                if let Ok(mut s) = state_lock().write() {
                    s.loading_models = false;
                    s.last_error = format!("Ollama HTTP {code}: {}", body.chars().take(200).collect::<String>());
                    s.status = "Model scan failed.".to_string();
                }
            }
            Err(e) => {
                if let Ok(mut s) = state_lock().write() {
                    s.loading_models = false;
                    s.last_error = e;
                    s.status = "Ollama unreachable.".to_string();
                }
            }
        }
    });
}

fn parse_chat_reply(body: &str) -> String {
    // 1. Standard single JSON response from /api/chat or /api/generate
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(txt) = v.pointer("/message/content").and_then(|x| x.as_str()) {
            return txt.to_string();
        }
        if let Some(txt) = v.get("response").and_then(|x| x.as_str()) {
            return txt.to_string();
        }
        return serde_json::to_string_pretty(&v).unwrap_or_else(|_| body.to_string());
    }
    // 2. Fallback: NDJSON stream chunks
    let mut combined = String::new();
    for line in body.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(l) {
            if let Some(part) = v.pointer("/message/content").and_then(|x| x.as_str()) {
                combined.push_str(part);
            } else if let Some(part) = v.get("response").and_then(|x| x.as_str()) {
                combined.push_str(part);
            }
        }
    }
    if !combined.is_empty() {
        combined
    } else {
        body.to_string()
    }
}

pub fn send_chat_async(
    base_url: String,
    model: String,
    prompt: String,
    temperature: f64,
    num_ctx: u64,
    json_mode: String,
    json_schema: String,
) {
    if model.trim().is_empty() || prompt.trim().is_empty() {
        return;
    }
    if let Ok(mut s) = state_lock().write() {
        s.generating = true;
        s.last_prompt = prompt.clone();
        s.last_model = model.clone();
        s.last_reply.clear();
        s.last_error.clear();
        s.status = format!("Running {model} (ctx {num_ctx})...");
    }

    let dir = phoenix_darkcord::darkcord_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(
        dir.join("darkcord_ai_last.json"),
        serde_json::to_string_pretty(&json!({
            "prompt": prompt,
            "model": model,
            "provider": "ollama",
            "num_ctx": num_ctx,
            "format": json_mode,
        }))
        .unwrap_or_default(),
    );

    std::thread::spawn(move || {
        let mut payload = json!({
            "model": model,
            "stream": false,
            "messages": [
                { "role": "user", "content": prompt }
            ],
            "options": {
                "temperature": temperature,
                "num_ctx": num_ctx
            }
        });

        match json_mode.as_str() {
            "json" => {
                payload["format"] = json!("json");
            }
            "schema" => {
                if !json_schema.trim().is_empty() {
                    if let Ok(parsed_schema) = serde_json::from_str::<Value>(&json_schema) {
                        payload["format"] = parsed_schema;
                    } else {
                        payload["format"] = json!("json");
                    }
                } else {
                    payload["format"] = json!("json");
                }
            }
            _ => {}
        }

        let body_str = serde_json::to_string(&payload).unwrap_or_default();
        // Long read timeout (600s) so large models (32B/70B/405B+) and huge contexts finish cleanly.
        match http_request(&base_url, "POST", "/api/chat", Some(&body_str), 600) {
            Ok((200..=299, resp_body)) => {
                let reply = parse_chat_reply(&resp_body);
                let _ = std::fs::write(
                    dir.join("darkcord_ai_last.json"),
                    serde_json::to_string_pretty(&json!({
                        "prompt": prompt,
                        "reply": reply,
                        "model": model,
                        "provider": "ollama",
                        "num_ctx": num_ctx,
                        "format": json_mode,
                    }))
                    .unwrap_or_default(),
                );
                if let Ok(mut s) = state_lock().write() {
                    s.generating = false;
                    s.last_reply = reply;
                    s.status = format!("Reply received from {model}.");
                }
            }
            Ok((code, resp_body)) => {
                if let Ok(mut s) = state_lock().write() {
                    s.generating = false;
                    s.last_error = format!("Ollama HTTP {code}: {}", resp_body.chars().take(400).collect::<String>());
                    s.status = "Generation failed.".to_string();
                }
            }
            Err(e) => {
                if let Ok(mut s) = state_lock().write() {
                    s.generating = false;
                    s.last_error = e;
                    s.status = "Ollama unreachable.".to_string();
                }
            }
        }
    });
}
