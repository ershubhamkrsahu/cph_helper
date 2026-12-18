use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
#[cfg(unix)]
use std::os::unix::io::FromRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;

const CPP_TEMPLATE: &str = r#"#include <bits/stdc++.h>
using namespace std;

#define int long long
#define endl '\n'
#define all(x) (x).begin(), (x).end()

void solve() {
    
}

signed main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);

    int t = 1;
    cin >> t;
    while (t--) solve();
    return 0;
}
"#;

const PY_TEMPLATE: &str = r#"import sys
input = sys.stdin.readline


def solve():
    pass


if __name__ == "__main__":
    solve()
"#;

const JAVA_TEMPLATE: &str = r#"import java.io.*;
import java.util.*;

public class {class_name} {
    public static void main(String[] args) throws Exception {
        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        StringBuilder out = new StringBuilder();
        System.out.print(out);
    }
}
"#;

#[derive(Deserialize)]
struct TestCase {
    #[serde(default)]
    input: String,
    #[serde(default)]
    output: String,
}

#[derive(Deserialize)]
struct ProblemPayload {
    #[serde(default = "default_group")]
    group: String,
    #[serde(default = "default_name")]
    name: String,
    #[serde(default)]
    tests: Vec<TestCase>,
}

fn default_group() -> String {
    "General".to_string()
}

fn default_name() -> String {
    "Problem".to_string()
}

#[derive(Clone, Copy)]
enum Lang {
    Cpp,
    Py,
    Java,
}

impl Lang {
    fn from_str(s: &str) -> Self {
        match s {
            "py" => Self::Py,
            "java" => Self::Java,
            _ => Self::Cpp,
        }
    }
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
}

fn sanitize(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_underscore = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
            out.push(ch);
            prev_underscore = false;
        } else if !prev_underscore {
            out.push('_');
            prev_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "problem".to_string()
    } else {
        trimmed.to_string()
    }
}

fn sanitize_java_class(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        format!("Solution_{out}")
    } else {
        out
    }
}

fn zed_db_path() -> PathBuf {
    if cfg!(target_os = "macos") {
        home_dir().join("Library/Application Support/Zed/db/0-stable/db.sqlite")
    } else if cfg!(target_os = "windows") {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home_dir)
            .join("Zed/db/0-stable/db.sqlite")
    } else {
        home_dir().join(".local/share/zed/db/0-stable/db.sqlite")
    }
}

fn get_active_zed_workspace() -> Option<PathBuf> {
    let db_path = zed_db_path();
    if !db_path.is_file() {
        return None;
    }
    let conn = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let mut stmt = conn
        .prepare(
            "SELECT paths FROM workspaces WHERE paths IS NOT NULL AND paths != '' ORDER BY timestamp DESC LIMIT 1",
        )
        .ok()?;
    let paths: String = stmt.query_row([], |row| row.get(0)).ok()?;
    let first = paths.lines().next()?.trim();
    let p = PathBuf::from(first);
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
enum EditorChoice {
    Auto,
    Zed,
    Vscode,
}

impl EditorChoice {
    fn from_str(s: &str) -> Self {
        match s {
            "zed" => Self::Zed,
            "vscode" | "code" => Self::Vscode,
            _ => Self::Auto,
        }
    }
}

fn is_process_running(name: &str) -> bool {
    #[cfg(unix)]
    {
        Command::new("pgrep")
            .args(["-x", name])
            .output()
            .is_ok_and(|o| o.status.success())
    }
    #[cfg(windows)]
    {
        Command::new("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {name}.exe")])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(name))
    }
}

fn open_in_editor(src_file: &Path, editor: EditorChoice) {
    let use_vscode = match editor {
        EditorChoice::Vscode => true,
        EditorChoice::Zed => false,
        EditorChoice::Auto => is_process_running("code") && !is_process_running("zed-editor"),
    };

    if use_vscode {
        let cmd = if cfg!(windows) { "code.cmd" } else { "code" };
        let _ = Command::new(cmd).arg("-r").arg(src_file).output();
        #[cfg(target_os = "linux")]
        let _ = Command::new("hyprctl")
            .args(["dispatch", "focuswindow", "class:code"])
            .output();
    } else {
        let cmd = if cfg!(target_os = "linux") { "zeditor" } else { "zed" };
        let _ = Command::new(cmd).arg("-e").arg(src_file).output();
        #[cfg(target_os = "linux")]
        let _ = Command::new("hyprctl")
            .args(["dispatch", "focuswindow", "class:dev.zed.Zed"])
            .output();
    }
}

fn resolve_lang(cli_lang: Option<&str>) -> Lang {
    if let Some(l) = cli_lang {
        return Lang::from_str(l);
    }
    let lang_file = home_dir().join(".cache/cph-io/default_lang");
    if let Ok(s) = fs::read_to_string(lang_file) {
        return Lang::from_str(s.trim());
    }
    if let Ok(s) = env::var("CPH_LANG") {
        return Lang::from_str(s.trim());
    }
    Lang::Cpp
}

fn process_payload(body: &[u8], base_dir: &Path, cli_lang: Option<&str>, editor: EditorChoice) -> Result<(), String> {
    let lang = resolve_lang(cli_lang);
    let payload: ProblemPayload =
        serde_json::from_slice(body).map_err(|e| format!("invalid JSON: {e}"))?;

    let group = sanitize(&payload.group);
    let name = sanitize(&payload.name);

    let target_dir = match get_active_zed_workspace() {
        Some(ws) => ws,
        None => base_dir.join(group),
    };
    fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;

    let (src_file, template) = match lang {
        Lang::Py => (target_dir.join(format!("{name}.py")), PY_TEMPLATE.to_string()),
        Lang::Java => {
            let class_name = sanitize_java_class(&name);
            (
                target_dir.join(format!("{class_name}.java")),
                JAVA_TEMPLATE.replace("{class_name}", &class_name),
            )
        }
        Lang::Cpp => (
            target_dir.join(format!("{name}.cpp")),
            CPP_TEMPLATE.to_string(),
        ),
    };

    if !src_file.exists() {
        fs::write(&src_file, template).map_err(|e| e.to_string())?;
    }

    let tests_dir = home_dir().join(".cache/cph-tests").join(&name);
    fs::create_dir_all(&tests_dir).map_err(|e| e.to_string())?;
    for (idx, test) in payload.tests.iter().enumerate() {
        let n = idx + 1;
        fs::write(tests_dir.join(format!("{n}.in")), &test.input).map_err(|e| e.to_string())?;
        fs::write(tests_dir.join(format!("{n}.out")), &test.output).map_err(|e| e.to_string())?;
    }

    let io_dir = home_dir().join(".cache/cph-io");
    fs::create_dir_all(&io_dir).map_err(|e| e.to_string())?;
    fs::write(io_dir.join("last_src"), src_file.to_string_lossy().as_ref())
        .map_err(|e| e.to_string())?;

    open_in_editor(&src_file, editor);
    Ok(())
}

fn handle_client(stream: TcpStream, base_dir: &Path, cli_lang: Option<&str>, editor: EditorChoice) {
    let mut writer = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut reader = BufReader::new(stream);
    let mut content_length: usize = 0;

    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    break;
                }
                if let Some((k, v)) = trimmed.split_once(':') {
                    if k.eq_ignore_ascii_case("Content-Length") {
                        if let Ok(len) = v.trim().parse::<usize>() {
                            content_length = len;
                        }
                    }
                }
            }
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        let _ = writer.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n");
        return;
    }

    match process_payload(&body, base_dir, cli_lang, editor) {
        Ok(()) => {
            let _ = writer.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
        Err(err) => {
            let msg = err.as_bytes();
            let header = format!(
                "HTTP/1.1 500 Internal Server Error\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                msg.len()
            );
            let _ = writer.write_all(header.as_bytes());
            let _ = writer.write_all(msg);
        }
    }
    let _ = writer.flush();
}

fn expand_tilde(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        home_dir().join(rest)
    } else if p == "~" {
        home_dir()
    } else {
        PathBuf::from(p)
    }
}

fn main() {
    let mut port: u16 = 10045;
    let mut dir = home_dir().join("Work/problems");
    let mut cli_lang: Option<String> = None;
    let mut editor_str = env::var("CPH_EDITOR").unwrap_or_else(|_| "auto".to_string());

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => {
                if let Some(v) = args.next() {
                    if let Ok(p) = v.parse::<u16>() {
                        port = p;
                    }
                }
            }
            "--dir" => {
                if let Some(v) = args.next() {
                    dir = expand_tilde(&v);
                }
            }
            "--lang" => {
                if let Some(v) = args.next() {
                    cli_lang = Some(v);
                }
            }
            "--editor" => {
                if let Some(v) = args.next() {
                    editor_str = v;
                }
            }
            _ => {}
        }
    }

    let _ = fs::create_dir_all(&dir);
    let editor = EditorChoice::from_str(&editor_str);

    #[cfg(unix)]
    if env::var("LISTEN_FDS").ok().as_deref() == Some("1") {
        let listener = unsafe { TcpListener::from_raw_fd(3) };
        if let Ok((stream, _)) = listener.accept() {
            handle_client(stream, &dir, cli_lang.as_deref(), editor);
        }
        return;
    }

    if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
        for stream in listener.incoming().flatten() {
            handle_client(stream, &dir, cli_lang.as_deref(), editor);
        }
    }
}
