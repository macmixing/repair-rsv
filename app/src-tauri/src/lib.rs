use serde::Serialize;
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
#[cfg(target_os = "macos")]
use tauri::{
    menu::{AboutMetadataBuilder, Menu, MenuBuilder, SubmenuBuilder},
    Wry,
};
use tauri::{
    path::BaseDirectory,
    AppHandle, Emitter, Manager,
};

/// Windows process creation flag that keeps helper processes from opening a console window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct RepairState {
    child_pid: Mutex<Option<u32>>,
    cancelled: AtomicBool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepairEvent {
    kind: String,
    percent: Option<f64>,
    status: Option<String>,
    output_path: Option<String>,
}

#[tauri::command]
fn start_repair(
    app: AppHandle,
    state: tauri::State<'_, RepairState>,
    donor_path: String,
    broken_path: String,
) -> Result<(), String> {
    if state.child_pid.lock().map_err(|_| "Repair state is locked")?.is_some() {
        return Err("A repair is already running.".to_string());
    }

    let donor = PathBuf::from(&donor_path);
    let broken = PathBuf::from(&broken_path);

    if !donor.is_file() {
        return Err("Donor clip does not exist.".to_string());
    }

    if !broken.is_file() {
        return Err("Broken RSV file does not exist.".to_string());
    }

    let tool = resolve_tool_path(&app)?;
    let output_path = expected_output_path(&broken);

    let tool_display = tool.to_string_lossy().to_string();

    let mut command = Command::new(&tool);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .arg("-rsv")
        .arg(&donor)
        .arg(&broken)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Failed to start repair: {error}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let child_pid = child.id();

    state.cancelled.store(false, Ordering::SeqCst);
    *state.child_pid.lock().map_err(|_| "Repair state is locked")? = Some(child_pid);

    emit_event(
        &app,
        "started",
        Some(0.0),
        Some("Repair started.".to_string()),
        None,
    );
    emit_event(
        &app,
        "status",
        None,
        Some(format!("Running helper: {tool_display}")),
        None,
    );

    if let Some(stdout) = stdout {
        spawn_output_reader(app.clone(), stdout, true);
    }

    if let Some(stderr) = stderr {
        spawn_output_reader(app.clone(), stderr, false);
    }

    let app_for_wait = app.clone();
    thread::spawn(move || {
        let state_for_wait = app_for_wait.state::<RepairState>();
        let exit_status = child.wait();

        if let Ok(mut guard) = state_for_wait.child_pid.lock() {
            *guard = None;
        }

        if state_for_wait.cancelled.load(Ordering::SeqCst) {
            emit_event(
                &app_for_wait,
                "cancelled",
                None,
                Some("Repair cancelled. Partial output may remain next to the RSV file.".to_string()),
                None,
            );
            return;
        }

        match exit_status {
            Ok(status) if status.success() => emit_event(
                &app_for_wait,
                "complete",
                Some(100.0),
                Some("Repair complete.".to_string()),
                Some(output_path.to_string_lossy().to_string()),
            ),
            Ok(status) => emit_event(
                &app_for_wait,
                "failed",
                None,
                Some(format!("Repair failed: {}.", describe_exit_status(status))),
                None,
            ),
            Err(error) => emit_event(
                &app_for_wait,
                "failed",
                None,
                Some(format!("Repair process failed: {error}")),
                None,
            ),
        }
    });

    Ok(())
}

#[tauri::command]
fn cancel_repair(state: tauri::State<'_, RepairState>) -> Result<(), String> {
    state.cancelled.store(true, Ordering::SeqCst);

    let pid = {
        let guard = state.child_pid.lock().map_err(|_| "Repair state is locked")?;
        *guard
    };

    match pid {
        Some(pid) => {
            #[cfg(windows)]
            let status = {
                use std::os::windows::process::CommandExt;
                Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()
            };
            #[cfg(not(windows))]
            let status = Command::new("kill")
                .arg("-TERM")
                .arg(pid.to_string())
                .status();
            let status = status
                .map_err(|error| format!("Failed to cancel repair: {error}"))?;

            if status.success() {
                Ok(())
            } else {
                Err(format!("Failed to cancel repair: kill exited with {status}"))
            }
        }
        None => Err("No repair is running.".to_string()),
    }
}

#[tauri::command]
fn reveal_output(output_path: String) -> Result<(), String> {
    let path = PathBuf::from(output_path);
    if !path.exists() {
        return Err("Output file does not exist yet.".to_string());
    }

    #[cfg(windows)]
    let result = {
        // explorer only parses /select,"<path>" with the quotes around the path alone;
        // arg() would quote the whole argument when the path has spaces.
        use std::os::windows::process::CommandExt;
        let mut arg = std::ffi::OsString::from("/select,\"");
        arg.push(&path);
        arg.push("\"");
        Command::new("explorer").raw_arg(arg).status()
    };
    #[cfg(not(windows))]
    let result = Command::new("open").arg("-R").arg(path).status();
    result
        .map_err(|error| format!("Failed to reveal output: {error}"))?;

    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(RepairState {
            child_pid: Mutex::new(None),
            cancelled: AtomicBool::new(false),
        })
        .setup(|_app| {
            #[cfg(target_os = "macos")]
            _app.set_menu(build_app_menu(_app.handle())?)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start_repair,
            cancel_repair,
            reveal_output
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Repair RSV");
}

#[cfg(target_os = "macos")]
fn build_app_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let about = AboutMetadataBuilder::new()
        .name(Some("Repair RSV"))
        .version(Some(env!("CARGO_PKG_VERSION")))
        .copyright(Some("© 2026 Dom Esposito"))
        .credits(Some("Builder: Dom Esposito\nLicense: GPL-3.0-or-later"))
        .build();

    let app_menu = SubmenuBuilder::new(app, "Repair RSV")
        .about(Some(about))
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;

    let window_menu = SubmenuBuilder::new(app, "Window")
        .minimize()
        .fullscreen()
        .separator()
        .close_window()
        .build()?;

    MenuBuilder::new(app)
        .items(&[&app_menu, &edit_menu, &window_menu])
        .build()
}

fn spawn_output_reader<R>(app: AppHandle, reader: R, parse_progress: bool)
where
    R: std::io::Read + Send + 'static,
{
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        let mut buffer = Vec::new();

        loop {
            buffer.clear();
            match reader.read_until(b'\r', &mut buffer) {
                Ok(0) => break,
                Ok(_) => {
                    for part in split_output_chunk(&buffer) {
                        if part.is_empty() {
                            continue;
                        }

                        if parse_progress {
                            if let Some(percent) = parse_percent(&part) {
                                emit_event(&app, "progress", Some(percent), None, None);
                                continue;
                            }
                        }

                        emit_event(&app, "status", None, Some(part), None);
                    }
                }
                Err(error) => {
                    emit_event(
                        &app,
                        "status",
                        None,
                        Some(format!("Output read error: {error}")),
                        None,
                    );
                    break;
                }
            }
        }
    });
}

fn split_output_chunk(buffer: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(buffer)
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn parse_percent(line: &str) -> Option<f64> {
    line.split_whitespace()
        .find_map(|token| token.strip_suffix('%')?.parse::<f64>().ok())
}

fn emit_event(
    app: &AppHandle,
    kind: &str,
    percent: Option<f64>,
    status: Option<String>,
    output_path: Option<String>,
) {
    let _ = app.emit(
        "repair-event",
        RepairEvent {
            kind: kind.to_string(),
            percent,
            status,
            output_path,
        },
    );
}

const TOOL: &str = if cfg!(windows) { "bin/untrunc-rsv.exe" } else { "bin/untrunc-rsv" };

fn resolve_tool_path(app: &AppHandle) -> Result<PathBuf, String> {
    if let Ok(resource_path) = app.path().resolve(TOOL, BaseDirectory::Resource) {
        if resource_path.is_file() {
            return Ok(resource_path);
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| "Cannot locate repository root.".to_string())?;
    let dev_path = repo_root.join(TOOL);

    if dev_path.is_file() {
        Ok(dev_path)
    } else {
        Err("Cannot find bundled untrunc-rsv binary.".to_string())
    }
}

fn expected_output_path(broken_path: &Path) -> PathBuf {
    PathBuf::from(format!("{}_fixed-rsv.MP4", broken_path.to_string_lossy()))
}

fn describe_exit_status(status: std::process::ExitStatus) -> String {
    if let Some(code) = status.code() {
        return format!("exit code {code}");
    }

    #[cfg(unix)]
    if let Some(signal) = status.signal() {
        return format!("terminated by signal {signal}");
    }

    "terminated without an exit code".to_string()
}
