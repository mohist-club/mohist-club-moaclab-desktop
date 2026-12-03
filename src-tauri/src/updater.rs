//! 自动更新：启动后在后台检查。发现新版本时不弹窗，只告诉网页（主题在标签栏右侧显示“更新”按钮），
//! 用户点按钮后再下载、安装并重启。

use std::sync::Mutex;

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

/// 检查到的新版本，等用户点“更新”。
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

pub fn check_in_background<R: Runtime>(app: AppHandle<R>) {
    app.manage(PendingUpdate::default());
    // 开发构建不检查更新。
    if cfg!(debug_assertions) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let Ok(updater) = app.updater() else { return };
        let Ok(Some(update)) = updater.check().await else { return };
        let version = update.version.clone();
        if let Some(state) = app.try_state::<PendingUpdate>() {
            *state.0.lock().unwrap() = Some(update);
        }
        notify_page(&app, &version);
    });
}

/// 告诉网页有新版本（页面之后重新加载时，bridge.js 会用 desktop_update_status 再问一次）。
fn notify_page<R: Runtime>(app: &AppHandle<R>, version: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let js = format!(
            "window.moaclabDesktop && window.moaclabDesktop._updateAvailable({})",
            serde_json::to_string(version).unwrap_or_default()
        );
        let _ = w.eval(js);
    }
}

/// 有待安装的新版本时返回版本号。
#[tauri::command]
pub fn desktop_update_status<R: Runtime>(app: AppHandle<R>) -> Option<String> {
    let state = app.try_state::<PendingUpdate>()?;
    let guard = state.0.lock().unwrap();
    guard.as_ref().map(|u| u.version.clone())
}

/// 马上检查一次新版本（主题的刷新按钮用）。有新版本时返回版本号，并像启动检查一样记下等待安装。
#[tauri::command]
pub async fn desktop_update_check<R: Runtime>(app: AppHandle<R>) -> Result<Option<String>, String> {
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let version = update.version.clone();
    if let Some(state) = app.try_state::<PendingUpdate>() {
        *state.0.lock().unwrap() = Some(update);
    }
    Ok(Some(version))
}

/// 下载并安装新版本，成功后重启客户端。
#[tauri::command]
pub async fn desktop_update_install<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    let update = app
        .try_state::<PendingUpdate>()
        .and_then(|s| s.0.lock().unwrap().take())
        .ok_or_else(|| "no update".to_string())?;
    match update.download_and_install(|_, _| {}, || {}).await {
        Ok(()) => app.restart(),
        Err(e) => {
            app.dialog()
                .message("更新失败，请稍后再试，或到 moaclab.com 下载最新版本。")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
            Err(e.to_string())
        }
    }
}
