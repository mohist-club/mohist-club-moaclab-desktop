//! 选文件：网页上的 <input type="file"> 在 macOS 客户端里不按 accept 过滤
//! （wry 打开 NSOpenPanel 时不传格式），所以网页可以改用这里的系统选文件窗口，
//! 带上格式过滤。网页只能读到用户刚在窗口里选的那个文件，读一次就作废。

use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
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

/// 读出刚选的文件，base64 编码。只能读一次。
///
/// 不用 tauri::ipc::Response 直接回二进制：macOS 上 moaclab.com 的页面走
/// postMessage 通道（自定义协议被站点 CSP 挡住），二进制会被序列化成 JSON
/// 数字数组，体积大约是原文件的 4 倍；base64 字符串只多三分之一。
#[tauri::command]
pub async fn desktop_read_picked_file<R: Runtime>(app: AppHandle<R>) -> Result<String, String> {
    let path = app
        .state::<PickedFile>()
        .0
        .lock()
        .unwrap()
        .take()
        .ok_or_else(|| "no-file".to_string())?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(base64(&bytes))
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn encodes_like_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0, 255, 128]), "AP+A");
    }
}
