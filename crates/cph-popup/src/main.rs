use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Key, Modifiers,
    RichText, Rounding, Stroke, Vec2,
};
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

const BG: Color32 = Color32::from_rgb(0x28, 0x2c, 0x34);
const SURFACE: Color32 = Color32::from_rgb(0x21, 0x25, 0x2b);
const BORDER: Color32 = Color32::from_rgb(0x3e, 0x44, 0x51);
const FG: Color32 = Color32::from_rgb(0xab, 0xb2, 0xbf);
const FG_DIM: Color32 = Color32::from_rgb(0x5c, 0x63, 0x70);
const ACCENT: Color32 = Color32::from_rgb(0x52, 0x8b, 0xff);
const GREEN: Color32 = Color32::from_rgb(0x98, 0xc3, 0x79);
const RED: Color32 = Color32::from_rgb(0xe0, 0x6c, 0x75);
const YELLOW: Color32 = Color32::from_rgb(0xe5, 0xc0, 0x7b);

const SUPPORTED_EXTS: &[&str] = &["cpp", "py", "java"];

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
}

fn io_dir() -> PathBuf {
    let dir = home_dir().join(".cache/cph-io");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn is_supported(p: &Path) -> bool {
    p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| SUPPORTED_EXTS.contains(&e))
}

fn resolve_source() -> Option<PathBuf> {
    let dir = io_dir();
    let last_src = dir.join("last_src");
    let last_cpp = dir.join("last_cpp");

    let arg = env::args().nth(1).unwrap_or_default();
    let zed_file = env::var("ZED_FILE").unwrap_or_default();

    for candidate in [arg, zed_file] {
        if !candidate.is_empty() {
            let p = PathBuf::from(&candidate);
            if is_supported(&p) {
                let _ = fs::write(&last_src, &candidate);
                return Some(p);
            }
        }
    }

    for fallback in [last_src, last_cpp] {
        if let Ok(text) = fs::read_to_string(&fallback) {
            let p = PathBuf::from(text.trim());
            if is_supported(&p) {
                return Some(p);
            }
        }
    }
    None
}

fn file_mtime_key(path: &Path) -> String {
    let ns = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}:{ns}", path.display())
}

enum WorkerMsg {
    Phase(String, Color32),
    Done {
        output: String,
        out_color: Color32,
        status: String,
        status_color: Color32,
    },
}

fn run_worker(src: PathBuf, inp: String, tx: Sender<WorkerMsg>, ctx: egui::Context) {
    let send_phase = |msg: &str, color: Color32| {
        let _ = tx.send(WorkerMsg::Phase(msg.to_string(), color));
        ctx.request_repaint();
    };
    let send_done = |output: String, out_color: Color32, status: String, status_color: Color32| {
        let _ = tx.send(WorkerMsg::Done {
            output,
            out_color,
            status,
            status_color,
        });
        ctx.request_repaint();
    };

    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut cached = false;

    let cmd: Vec<String> = match ext {
        "cpp" => {
            let tmp = env::temp_dir();
            let bin_name = if cfg!(windows) { "cph_popup_bin.exe" } else { "cph_popup_bin" };
            let bin_path = tmp.join(bin_name);
            let meta_path = tmp.join("cph_popup_meta");
            let mtime = file_mtime_key(&src);
            let need_compile = !(bin_path.is_file()
                && fs::read_to_string(&meta_path).is_ok_and(|m| m == mtime));

            if need_compile {
                send_phase("Compiling C++...", YELLOW);
                match Command::new("g++")
                    .args(["-std=c++20", "-O0", "-Wall"])
                    .arg(&src)
                    .arg("-o")
                    .arg(&bin_path)
                    .output()
                {
                    Ok(comp) if comp.status.success() => {
                        let _ = fs::write(&meta_path, mtime);
                    }
                    Ok(comp) => {
                        let _ = fs::remove_file(&meta_path);
                        send_done(
                            String::from_utf8_lossy(&comp.stderr).into_owned(),
                            RED,
                            "Compile Error".to_string(),
                            RED,
                        );
                        return;
                    }
                    Err(e) => {
                        send_done(
                            format!("Failed to launch g++: {e}"),
                            RED,
                            "Compile Error".to_string(),
                            RED,
                        );
                        return;
                    }
                }
            } else {
                cached = true;
            }
            vec![bin_path.to_string_lossy().into_owned()]
        }
        "java" => {
            let tmp = env::temp_dir();
            let class_dir = tmp.join("cph_java_classes");
            let _ = fs::create_dir_all(&class_dir);
            let meta_path = tmp.join("cph_java_meta");
            let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("Main");
            let class_file = class_dir.join(format!("{stem}.class"));
            let mtime = file_mtime_key(&src);
            let need_compile = !(class_file.is_file()
                && fs::read_to_string(&meta_path).is_ok_and(|m| m == mtime));

            if need_compile {
                send_phase("Compiling Java...", YELLOW);
                match Command::new("javac")
                    .arg("-d")
                    .arg(&class_dir)
                    .arg(&src)
                    .output()
                {
                    Ok(comp) if comp.status.success() => {
                        let _ = fs::write(&meta_path, mtime);
                    }
                    Ok(comp) => {
                        let _ = fs::remove_file(&meta_path);
                        send_done(
                            String::from_utf8_lossy(&comp.stderr).into_owned(),
                            RED,
                            "Compile Error".to_string(),
                            RED,
                        );
                        return;
                    }
                    Err(e) => {
                        send_done(
                            format!("Failed to launch javac: {e}"),
                            RED,
                            "Compile Error".to_string(),
                            RED,
                        );
                        return;
                    }
                }
            } else {
                cached = true;
            }
            vec![
                "java".to_string(),
                "-cp".to_string(),
                class_dir.to_string_lossy().into_owned(),
                stem.to_string(),
            ]
        }
        "py" => {
            let py_cmd = if cfg!(windows) { "python" } else { "python3" };
            vec![py_cmd.to_string(), src.to_string_lossy().into_owned()]
        }
        _ => {
            send_done(
                format!("Unsupported file type: .{ext}"),
                RED,
                "Unsupported".to_string(),
                RED,
            );
            return;
        }
    };

    send_phase("Running...", ACCENT);
    let t0 = Instant::now();

    let mut child = match Command::new(&cmd[0])
        .args(&cmd[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            send_done(
                format!("Failed to start process: {e}"),
                RED,
                "Runtime Error".to_string(),
                RED,
            );
            return;
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(inp.as_bytes());
    }

    let timeout = Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if t0.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    send_done(
                        "Time Limit Exceeded (5s)".to_string(),
                        YELLOW,
                        "TLE (>5s)".to_string(),
                        YELLOW,
                    );
                    return;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                send_done(
                    format!("Process wait error: {e}"),
                    RED,
                    "Runtime Error".to_string(),
                    RED,
                );
                return;
            }
        }
    }

    let elapsed_ms = t0.elapsed().as_millis();
    let out = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => {
            send_done(
                format!("Failed to read output: {e}"),
                RED,
                "Runtime Error".to_string(),
                RED,
            );
            return;
        }
    };

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let combined = if stderr.is_empty() {
        stdout.into_owned()
    } else {
        format!("{stdout}\n[stderr]\n{stderr}")
    };

    let _ = fs::write(io_dir().join("output.txt"), &combined);

    if !out.status.success() {
        let code = out
            .status
            .code()
            .map_or_else(|| "signal".to_string(), |c| c.to_string());
        let text = if combined.is_empty() {
            format!("Exited with code {code}")
        } else {
            combined
        };
        send_done(
            text,
            RED,
            format!("Runtime Error ({code}) • {elapsed_ms} ms"),
            RED,
        );
    } else {
        let tag = if cached { "OK (cached)" } else { "OK" };
        send_done(combined, GREEN, format!("{tag} • {elapsed_ms} ms"), GREEN);
    }
}

struct CphApp {
    src_path: Option<PathBuf>,
    file_label: String,
    input: String,
    output: String,
    out_color: Color32,
    status: String,
    status_color: Color32,
    font_size: f32,
    default_lang: String,
    running: bool,
    rx: Option<Receiver<WorkerMsg>>,
    focus_input_once: bool,
    auto_run_once: bool,
}

impl CphApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts_and_style(&cc.egui_ctx);

        let dir = io_dir();
        let input = fs::read_to_string(dir.join("input.txt")).unwrap_or_default();
        let font_size = fs::read_to_string(dir.join("font_size"))
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok())
            .map(|s| s.clamp(9.0, 24.0))
            .unwrap_or(13.0);

        let default_lang = fs::read_to_string(dir.join("default_lang"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| matches!(s.as_str(), "cpp" | "py" | "java"))
            .unwrap_or_else(|| "cpp".to_string());

        let src_path = resolve_source();
        let file_label = src_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "No source file".to_string());

        let auto_run_once = src_path.is_some() && !input.trim().is_empty();

        Self {
            src_path,
            file_label,
            input,
            output: String::new(),
            out_color: GREEN,
            status: "Ready".to_string(),
            status_color: FG_DIM,
            font_size,
            default_lang,
            running: false,
            rx: None,
            focus_input_once: true,
            auto_run_once,
        }
    }

    fn trigger_run(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        let src = resolve_source().or_else(|| self.src_path.clone());
        let Some(src) = src else {
            self.output = "No .cpp, .py, or .java file found. Open one in Zed first.".to_string();
            self.out_color = RED;
            self.status = "No file".to_string();
            self.status_color = RED;
            return;
        };
        self.src_path = Some(src.clone());
        if let Some(name) = src.file_name() {
            self.file_label = name.to_string_lossy().into_owned();
        }

        let _ = fs::write(io_dir().join("input.txt"), &self.input);
        self.running = true;
        self.status = "Starting...".to_string();
        self.status_color = YELLOW;

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let inp = self.input.clone();
        let ctx_clone = ctx.clone();
        thread::spawn(move || run_worker(src, inp, tx, ctx_clone));
    }

    fn copy_output(&mut self, ctx: &egui::Context) {
        if !self.output.is_empty() {
            ctx.copy_text(self.output.clone());
            self.status = "Copied!".to_string();
            self.status_color = ACCENT;
        }
    }
}

fn setup_fonts_and_style(ctx: &egui::Context) {
    let font_candidates = [
        PathBuf::from("/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf"),
        home_dir().join("Library/Fonts/JetBrainsMonoNerdFont-Regular.ttf"),
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home_dir)
            .join("Microsoft/Windows/Fonts/JetBrainsMonoNerdFont-Regular.ttf"),
    ];
    if let Some(bytes) = font_candidates.iter().find_map(|p| fs::read(p).ok()) {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            "JetBrainsMono".to_owned(),
            FontData::from_owned(bytes).into(),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "JetBrainsMono".to_owned());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "JetBrainsMono".to_owned());
        ctx.set_fonts(fonts);
    }

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = SURFACE;
    visuals.selection.bg_fill = BORDER;
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, FG);
    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, FG);
    visuals.widgets.hovered.bg_fill = BORDER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, FG);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    ctx.set_visuals(visuals);
}

impl eframe::App for CphApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Poll worker thread messages
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    WorkerMsg::Phase(text, color) => {
                        self.status = text;
                        self.status_color = color;
                    }
                    WorkerMsg::Done {
                        output,
                        out_color,
                        status,
                        status_color,
                    } => {
                        self.running = false;
                        self.output = output;
                        self.out_color = out_color;
                        self.status = status;
                        self.status_color = status_color;
                    }
                }
            }
        }
        if !self.running {
            self.rx = None;
        }

        // Global keyboard shortcuts (consume before TextEdit steals Ctrl+S / Ctrl+L)
        let mut do_run = false;
        let mut do_clear = false;
        let mut do_copy = false;
        let mut do_close = false;

        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::Escape)
                || i.consume_key(Modifiers::CTRL, Key::Space)
                || i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Q)
            {
                do_close = true;
            }
            if i.consume_key(Modifiers::CTRL, Key::S)
                || i.consume_key(Modifiers::CTRL, Key::Enter)
            {
                do_run = true;
            }
            if i.consume_key(Modifiers::CTRL, Key::L) {
                do_clear = true;
            }
            if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::C) {
                do_copy = true;
            }
        });

        if do_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if do_clear {
            self.input.clear();
            self.focus_input_once = true;
        }
        if do_copy {
            self.copy_output(ctx);
        }
        if do_run || self.auto_run_once {
            self.auto_run_once = false;
            self.trigger_run(ctx);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(BG).inner_margin(12.0))
            .show(ctx, |ui| {
                // Header card
                egui::Frame::none()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&self.file_label)
                                    .color(FG)
                                    .font(FontId::monospace(13.0))
                                    .strong(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(&self.status)
                                            .color(self.status_color)
                                            .font(FontId::monospace(12.0)),
                                    );
                                    if self.running {
                                        ui.add(egui::Spinner::new().size(14.0).color(self.status_color));
                                    }
                                },
                            );
                        });
                    });

                ui.add_space(10.0);

                // Compute responsive half-heights so Input and Output always fit cleanly
                let footer_h = 30.0;
                let headers_h = 128.0;
                let avail_boxes_h = (ui.available_height() - footer_h - headers_h).max(100.0);
                let each_box_h = avail_boxes_h * 0.5;

                // Input header
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("INPUT")
                            .color(FG_DIM)
                            .font(FontId::monospace(11.5))
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let clear_btn = egui::Button::new(
                            RichText::new("Clear (Ctrl+L)")
                                .color(FG_DIM)
                                .font(FontId::monospace(10.5)),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE);
                        if ui.add(clear_btn).clicked() {
                            self.input.clear();
                            self.focus_input_once = true;
                        }
                    });
                });
                ui.add_space(4.0);

                // Input editor box
                egui::Frame::none()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_min_height(each_box_h);
                        ui.set_max_height(each_box_h);
                        egui::ScrollArea::vertical()
                            .id_salt("input_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let resp = ui.add_sized(
                                    Vec2::new(ui.available_width(), each_box_h - 16.0),
                                    egui::TextEdit::multiline(&mut self.input)
                                        .font(FontId::monospace(self.font_size))
                                        .text_color(FG)
                                        .frame(false),
                                );
                                if self.focus_input_once {
                                    resp.request_focus();
                                    self.focus_input_once = false;
                                }
                            });
                    });

                ui.add_space(10.0);

                // Output header with smooth rounded buttons
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("OUTPUT")
                            .color(FG_DIM)
                            .font(FontId::monospace(11.5))
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let run_label = if self.running {
                            "Running..."
                        } else {
                            "Run (Ctrl+S)"
                        };
                        let run_btn = egui::Button::new(
                            RichText::new(run_label)
                                .color(Color32::WHITE)
                                .font(FontId::monospace(11.5))
                                .strong(),
                        )
                        .fill(if self.running { BORDER } else { ACCENT })
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(150.0, 32.0));

                        if ui.add_enabled(!self.running, run_btn).clicked() {
                            self.trigger_run(ctx);
                        }

                        ui.add_space(6.0);

                        let copy_btn = egui::Button::new(
                            RichText::new("Copy")
                                .color(FG)
                                .font(FontId::monospace(11.5)),
                        )
                        .fill(SURFACE)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(84.0, 32.0));

                        if ui.add(copy_btn).clicked() {
                            self.copy_output(ctx);
                        }
                    });
                });
                ui.add_space(4.0);

                // Output box (dimmed while running)
                let shown_color = if self.running { FG_DIM } else { self.out_color };
                egui::Frame::none()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_min_height(each_box_h);
                        ui.set_max_height(each_box_h);
                        egui::ScrollArea::vertical()
                            .id_salt("output_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let mut display = self.output.as_str();
                                ui.add_sized(
                                    Vec2::new(ui.available_width(), each_box_h - 16.0),
                                    egui::TextEdit::multiline(&mut display)
                                        .font(FontId::monospace(self.font_size))
                                        .text_color(shown_color)
                                        .frame(false),
                                );
                            });
                    });

                ui.add_space(6.0);

                // Footer hints + live font size slider
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Ctrl+S/Enter: Run • Ctrl+A: Select All • Ctrl+L: Clear • Esc/Ctrl+Space: Close")
                            .color(FG_DIM)
                            .font(FontId::monospace(10.0)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let old_size = self.font_size;
                        let slider = egui::Slider::new(&mut self.font_size, 9.0..=24.0)
                            .step_by(1.0)
                            .max_decimals(0)
                            .show_value(true);
                        if ui.add(slider).changed() && (self.font_size - old_size).abs() > f32::EPSILON {
                            let _ = fs::write(
                                io_dir().join("font_size"),
                                format!("{}", self.font_size as i32),
                            );
                        }
                        ui.label(
                            RichText::new("Font:")
                                .color(FG_DIM)
                                .font(FontId::monospace(10.0)),
                        );

                        ui.add_space(10.0);

                        for (code, label) in [("java", "Java"), ("py", "Py"), ("cpp", "C++")] {
                            let selected = self.default_lang == code;
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .color(if selected { Color32::WHITE } else { FG_DIM })
                                    .font(FontId::monospace(10.0)),
                            )
                            .fill(if selected { ACCENT } else { SURFACE })
                            .stroke(Stroke::new(1.0_f32, if selected { ACCENT } else { BORDER }))
                            .rounding(Rounding::same(5.0))
                            .min_size(Vec2::new(36.0, 20.0));
                            if ui.add(btn).clicked() && !selected {
                                self.default_lang = code.to_string();
                                let _ = fs::write(io_dir().join("default_lang"), code);
                            }
                        }
                        ui.label(
                            RichText::new("New:")
                                .color(FG_DIM)
                                .font(FontId::monospace(10.0)),
                        );
                    });
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let src_path = resolve_source();
    let title = src_path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| format!("CPH Runner — {}", n.to_string_lossy()))
        .unwrap_or_else(|| "CPH Runner".to_string());

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([740.0, 780.0])
            .with_min_inner_size([420.0, 360.0])
            .with_always_on_top(),
        ..Default::default()
    };

    eframe::run_native(
        "cph-popup",
        native_options,
        Box::new(|cc| Ok(Box::new(CphApp::new(cc)))),
    )
}
