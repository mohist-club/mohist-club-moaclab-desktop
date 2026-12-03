//! 选文件：网页上的 <input type="file"> 在 macOS 客户端里不按 accept 过滤
//! （wry 打开 NSOpenPanel 时不传格式），所以网页可以改用这里的系统选文件窗口，
//! 带上格式过滤。网页只能读到用户刚在窗口里选的那个文件，读一次就作废。

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::DialogExt;

/// 网页最多能读的文件大小。
const MAX_BYTES: u64 = 512 * 1024 * 1024;

/// 用户刚选的文件，等网页来读。
#[derive(Default)]
pub struct PickedFile(Mutex<Option<PathBuf>>);

#[derive(Serialize)]
pub struct Picked {
    name: String,
    size: u64,
}

fn clean_extensions(extensions: Vec<String>) -> Vec<String> {
    extensions
        .into_iter()
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|e| {
            !e.is_empty()
                && e.len() <= 16
                && e.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .take(64)
        .collect()
}

/// 打开系统选文件窗口。选了文件返回文件名和大小，取消返回 null。
#[tauri::command]
pub async fn desktop_pick_file<R: Runtime>(
    app: AppHandle<R>,
    title: Option<String>,
    label: Option<String>,
    extensions: Vec<String>,
) -> Result<Option<Picked>, String> {
    let extensions = clean_extensions(extensions);
    let mut dialog = app.dialog().file();
    if let Some(title) = title.filter(|t| !t.is_empty()) {
        dialog = dialog.set_title(title);
    }
    if !extensions.is_empty() {
        let refs: Vec<&str> = extensions.iter().map(String::as_str).collect();
        let label = label
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| "Files".into());
        dialog = dialog.add_filter(label, &refs);
    }

    // async 命令不在主线程上跑，可以等窗口关闭
    let picked = dialog.blocking_pick_file();
    let state = app.state::<PickedFile>();
    *state.0.lock().unwrap() = None;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;

    // 窗口的过滤之外再查一遍扩展名
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if !extensions.is_empty() && !extensions.contains(&ext) {
        return Err("unsupported".into());
    }
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err("too-large".into());
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
        .to_string();
    *state.0.lock().unwrap() = Some(path);
    Ok(Some(Picked { name, size }))
}

/// 读出刚选的文件（二进制）。只能读一次。
#[tauri::command]
pub async fn desktop_read_picked_file<R: Runtime>(app: AppHandle<R>) -> Result<Response, String> {
    let path = app
        .state::<PickedFile>()
        .0
        .lock()
        .unwrap()
        .take()
        .ok_or_else(|| "no-file".to_string())?;
    let bytes = tauri::async_runtime::spawn_blocking(move || std::fs::read(path))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}
