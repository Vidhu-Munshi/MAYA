use std::collections::HashMap;
use std::process::Command;

use crate::value::Value;

pub(crate) fn is_builtin_module(module: &str) -> bool {
    matches!(
        module,
        "math"
            | "ml"
            | "numpy"
            | "sklearn.linear_model"
            | "sklearn.neighbors"
            | "sklearn.naive_bayes"
            | "nn"
            | "maya.nn"
            | "env"
            | "maya.env"
            | "thread"
            | "maya.thread"
            | "python"
            | "maya.python"
            | "java"
            | "maya.java"
            | "gui"
            | "maya.gui"
            | "time"
            | "maya.time"
            | "io"
            | "maya.io"
    )
}

pub(crate) fn call_time(name: &str, args: &[Value]) -> Result<Value, String> {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    match (name, args) {
        ("now_ms", []) => {
            let ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| "system clock is before UNIX_EPOCH".to_string())?
                .as_millis();
            Ok(Value::Integer(ms as i64))
        }
        ("now_secs", []) => {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| "system clock is before UNIX_EPOCH".to_string())?
                .as_secs();
            Ok(Value::Integer(secs as i64))
        }
        ("sleep_ms", [Value::Integer(ms)]) => {
            if !(0..=5_000).contains(ms) {
                return Err("time.sleep_ms expects 0..=5000 ms".to_string());
            }
            std::thread::sleep(Duration::from_millis(*ms as u64));
            Ok(Value::Null)
        }
        _ => Err(format!("unknown or invalid call to 'time.{name}'")),
    }
}

pub(crate) fn call_io(name: &str, args: &[Value]) -> Result<Value, String> {
    match (name, args) {
        ("read", [Value::String(path)]) => std::fs::read_to_string(path)
            .map(Value::String)
            .map_err(|err| format!("cannot read '{path}': {err}")),
        ("write", [Value::String(path), Value::String(content)]) => std::fs::write(path, content)
            .map(|()| Value::Boolean(true))
            .map_err(|err| format!("cannot write '{path}': {err}")),
        ("exists", [Value::String(path)]) => {
            Ok(Value::Boolean(std::path::Path::new(path).exists()))
        }
        _ => Err(format!("unknown or invalid call to 'io.{name}'")),
    }
}

pub(crate) fn call_env(name: &str, args: &[Value]) -> Result<Value, String> {
    match (name, args) {
        ("get", [Value::String(key)]) => {
            Ok(std::env::var(key).map(Value::String).unwrap_or(Value::Null))
        }
        ("set", [Value::String(key), value]) => {
            std::env::set_var(key, value.to_string());
            Ok(Value::Boolean(true))
        }
        ("exists", [Value::String(key)]) => Ok(Value::Boolean(std::env::var_os(key).is_some())),
        ("get", _) => Err("env.get expects one key string".to_string()),
        ("set", _) => Err("env.set expects (key, value)".to_string()),
        ("exists", _) => Err("env.exists expects one key string".to_string()),
        _ => Err(format!("unknown native function 'env.{name}'")),
    }
}

pub(crate) fn call_python(name: &str, args: &[Value]) -> Result<Value, String> {
    match (name, args) {
        ("eval", [Value::String(code)]) => run_python(code, &[]).map(Value::String),
        ("call", [Value::String(module), Value::String(func), Value::List(call_args)]) => {
            let payload = value_list_to_json(call_args)?;
            let script = "import importlib, json, sys; m=importlib.import_module(sys.argv[1]); r=getattr(m, sys.argv[2])(*json.loads(sys.argv[3])); print(json.dumps(r))";
            let raw = run_python(script, &[module, func, &payload])?;
            json_to_value(raw.trim())
        }
        ("list_packages", []) => {
            let script = "import importlib.metadata as m; print('\\n'.join(sorted(f\"{d.metadata['Name']}=={d.version}\" for d in m.distributions())))";
            run_python(script, &[]).map(Value::String)
        }
        ("install", [Value::String(package)]) => {
            let valid_spec = !package.is_empty()
                && !package.starts_with('-')
                && package.bytes().all(|b| {
                    b.is_ascii_alphanumeric()
                        || matches!(
                            b,
                            b'.' | b'_'
                                | b'-'
                                | b'<'
                                | b'>'
                                | b'='
                                | b'!'
                                | b'~'
                                | b','
                                | b'['
                                | b']'
                        )
                });
            if !valid_spec {
                return Err(
                    "python.install expects a valid PyPI package spec (no URLs, paths, or flags)"
                        .to_string(),
                );
            }
            let out = python_command()
                .args(["-m", "pip", "install", package])
                .output()
                .map_err(|e| format!("failed to run pip: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "pip install failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            Ok(Value::String(
                String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
            ))
        }
        ("eval", _) => Err("python.eval expects one code string".to_string()),
        ("call", _) => Err("python.call expects (module, function, args_list)".to_string()),
        ("install", _) => Err("python.install expects one package name string".to_string()),
        _ => Err(format!("unknown native function 'python.{name}'")),
    }
}

pub(crate) fn call_java(name: &str, args: &[Value]) -> Result<Value, String> {
    match (name, args) {
        ("run", [Value::String(class_name), Value::List(call_args)]) => {
            let mut cmd = Command::new("java");
            cmd.arg(class_name);
            for arg in call_args {
                cmd.arg(arg.to_string());
            }
            let out = cmd
                .output()
                .map_err(|e| format!("failed to launch java: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "java exited with error: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            Ok(Value::String(
                String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
            ))
        }
        ("version", []) => {
            let out = Command::new("java")
                .arg("-version")
                .output()
                .map_err(|e| format!("failed to launch java: {e}"))?;
            let text = if out.stderr.is_empty() {
                String::from_utf8_lossy(&out.stdout)
            } else {
                String::from_utf8_lossy(&out.stderr)
            };
            Ok(Value::String(text.trim().to_string()))
        }
        _ => Err(format!("unknown native function 'java.{name}'")),
    }
}

pub(crate) fn call_gui(name: &str, args: &[Value]) -> Result<Value, String> {
    match (name, args) {
        ("alert", [Value::String(title), Value::String(message)]) => {
            show_alert(title, message)?;
            Ok(Value::Boolean(true))
        }
        (
            "window",
            [Value::String(title), Value::Integer(width), Value::Integer(height), Value::String(label), Value::String(button)],
        ) => {
            show_window(title, *width, *height, label, button)?;
            Ok(Value::Boolean(true))
        }
        ("alert", _) => Err("gui.alert expects (title, message)".to_string()),
        ("window", _) => {
            Err("gui.window expects (title, width, height, label, button_text)".to_string())
        }
        _ => Err(format!("unknown native function 'gui.{name}'")),
    }
}

fn python_command() -> Command {
    if let Ok(custom) = std::env::var("MAYA_PYTHON") {
        if !custom.trim().is_empty() {
            return Command::new(custom);
        }
    }
    Command::new("python")
}

fn run_python(script: &str, args: &[&str]) -> Result<String, String> {
    let mut candidates = Vec::new();
    if let Ok(custom) = std::env::var("MAYA_PYTHON") {
        if !custom.trim().is_empty() {
            candidates.push(custom);
        }
    }
    candidates.push("python".to_string());
    candidates.push("python3".to_string());

    let mut last_err = String::new();
    for bin in candidates {
        let mut cmd = Command::new(&bin);
        cmd.arg("-c").arg(script).args(args);
        match cmd.output() {
            Ok(out) if out.status.success() => {
                return Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string());
            }
            Ok(out) => {
                return Err(format!(
                    "python error: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(format!(
        "python interpreter not found (set MAYA_PYTHON env var if needed): {last_err}"
    ))
}

#[cfg(target_os = "windows")]
fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

fn show_alert(title: &str, message: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.MessageBox]::Show('{}', '{}') | Out-Null",
            ps_escape(message),
            ps_escape(title)
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| format!("gui.alert failed: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "display dialog \"{}\" with title \"{}\"",
            message.replace('"', "\\\""),
            title.replace('"', "\\\"")
        );
        Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|e| format!("gui.alert failed: {e}"))?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("zenity")
            .args(["--info", "--title", title, "--text", message])
            .status()
            .map_err(|e| format!("gui.alert requires zenity on Linux: {e}"))?;
        return Ok(());
    }
}

fn show_window(
    title: &str,
    width: i64,
    height: i64,
    label: &str,
    button: &str,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $f = New-Object System.Windows.Forms.Form; $f.Text = '{}'; $f.Width = {}; $f.Height = {}; \
             $l = New-Object System.Windows.Forms.Label; $l.Text = '{}'; $l.AutoSize = $true; $l.Left = 20; $l.Top = 20; \
             $b = New-Object System.Windows.Forms.Button; $b.Text = '{}'; $b.Left = 20; $b.Top = 60; \
             $b.Add_Click({{ $f.Close() }}); \
             $f.Controls.AddRange(@($l, $b)); [void]$f.ShowDialog()",
            ps_escape(title),
            width.max(120),
            height.max(100),
            ps_escape(label),
            ps_escape(button)
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| format!("gui.window failed: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (width, height, button);
        show_alert(title, label)
    }
}

pub(crate) fn value_to_json(value: &Value) -> Result<String, String> {
    match value {
        Value::Null => Ok("null".to_string()),
        Value::Boolean(b) => Ok(b.to_string()),
        Value::Integer(n) => Ok(n.to_string()),
        Value::Float(f) => Ok(f.to_string()),
        Value::String(s) => {
            let mut out = String::with_capacity(s.len() + 2);
            out.push('"');
            for ch in s.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    '\u{08}' => out.push_str("\\b"),
                    '\u{0C}' => out.push_str("\\f"),
                    c if (c as u32) < 0x20 => {
                        out.push_str(&format!("\\u{:04x}", c as u32));
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
            Ok(out)
        }
        Value::List(items) => value_list_to_json(items),
        Value::Dict(map) => {
            let parts = map
                .iter()
                .map(|(k, v)| {
                    Ok(format!(
                        "{}:{}",
                        value_to_json(&Value::String(k.clone()))?,
                        value_to_json(v)?
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(format!("{{{}}}", parts.join(",")))
        }
        _ => Err("value cannot be serialized for python.call".to_string()),
    }
}

fn value_list_to_json(items: &[Value]) -> Result<String, String> {
    let parts = items
        .iter()
        .map(value_to_json)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(format!("[{}]", parts.join(",")))
}

pub(crate) fn json_to_value(text: &str) -> Result<Value, String> {
    let mut parser = JsonParser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let val = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err("trailing characters in JSON response".to_string());
    }
    Ok(val)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self) -> Result<Value, String> {
        self.skip_ws();
        let Some(&b) = self.bytes.get(self.pos) else {
            return Err("unexpected end of JSON".to_string());
        };
        match b {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(Value::String),
            b't' => self.expect("true").map(|_| Value::Boolean(true)),
            b'f' => self.expect("false").map(|_| Value::Boolean(false)),
            b'n' => self.expect("null").map(|_| Value::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(format!("unexpected JSON byte '{}'", b as char)),
        }
    }

    fn expect(&mut self, lit: &str) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("expected JSON literal '{lit}'"))
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        let slice = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or("incomplete \\uXXXX escape in JSON string")?;
        let s = std::str::from_utf8(slice).map_err(|_| "invalid UTF-8 in \\uXXXX escape")?;
        let code =
            u16::from_str_radix(s, 16).map_err(|_| format!("invalid \\uXXXX escape '\\u{s}'"))?;
        self.pos += 4;
        Ok(code)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        let mut raw_start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            match b {
                b'"' => {
                    let chunk = std::str::from_utf8(&self.bytes[raw_start..self.pos])
                        .map_err(|_| "invalid UTF-8 in JSON string")?;
                    out.push_str(chunk);
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    let chunk = std::str::from_utf8(&self.bytes[raw_start..self.pos])
                        .map_err(|_| "invalid UTF-8 in JSON string")?;
                    out.push_str(chunk);
                    self.pos += 1;
                    let esc = *self.bytes.get(self.pos).ok_or("unterminated JSON escape")?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let unit = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&unit) {
                                if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                    return Err(
                                        "unpaired high surrogate in JSON string".to_string()
                                    );
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err("invalid low surrogate in JSON string".to_string());
                                }
                                let codepoint = 0x10000
                                    + (((unit as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                let ch = char::from_u32(codepoint)
                                    .ok_or("invalid Unicode scalar from surrogate pair")?;
                                out.push(ch);
                            } else if (0xDC00..=0xDFFF).contains(&unit) {
                                return Err("unpaired low surrogate in JSON string".to_string());
                            } else {
                                let ch = char::from_u32(unit as u32)
                                    .ok_or("invalid Unicode scalar in JSON string")?;
                                out.push(ch);
                            }
                        }
                        _ => return Err(format!("invalid JSON escape '\\{}'", esc as char)),
                    }
                    raw_start = self.pos;
                }
                c if c < 0x20 => {
                    return Err("unescaped control character in JSON string".to_string());
                }
                _ => {
                    self.pos += 1;
                }
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_number(&mut self) -> Result<Value, String> {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid UTF-8 in JSON number")?;
        if let Ok(n) = s.parse::<i64>() {
            Ok(Value::Integer(n))
        } else if let Ok(f) = s.parse::<f64>() {
            Ok(Value::Float(f))
        } else {
            Err(format!("invalid JSON number '{s}'"))
        }
    }

    fn parse_array(&mut self) -> Result<Value, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Ok(Value::List(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b',') => self.pos += 1,
                Some(&b']') => {
                    self.pos += 1;
                    return Ok(Value::List(items));
                }
                _ => return Err("expected ',' or ']' in JSON array".to_string()),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, String> {
        self.pos += 1;
        let mut map = HashMap::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Ok(Value::Dict(map));
        }
        loop {
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b'"') {
                return Err("expected string key in JSON object".to_string());
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return Err("expected ':' after JSON object key".to_string());
            }
            self.pos += 1;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b',') => self.pos += 1,
                Some(&b'}') => {
                    self.pos += 1;
                    return Ok(Value::Dict(map));
                }
                _ => return Err("expected ',' or '}' in JSON object".to_string()),
            }
        }
    }
}
