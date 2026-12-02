//! 启动后在后台检查更新；有新版本时询问用户，同意后下载、安装并重启。

use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

pub fn check_in_background<R: Runtime>(app: AppHandle<R>) {
    // 开发构建不检查更新。
    if cfg!(debug_assertions) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let Ok(updater) = app.updater() else { return };
        let Ok(Some(update)) = updater.check().await else { return };

        let version = update.version.clone();
        let ask_app = app.clone();
        app.dialog()
            .message(format!("Moaclab {version} 已发布，现在更新吗？更新完成后客户端会自动重启。"))
            .title("发现新版本")
            .kind(MessageDialogKind::Info)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "更新并重启".into(),
                "稍后".into(),
            ))
            .show(move |ok| {
                if !ok {
                    return;
                }
                tauri::async_runtime::spawn(async move {
                    if update.download_and_install(|_, _| {}, || {}).await.is_ok() {
                        ask_app.restart();
                    } else {
                        ask_app
                            .dialog()
                            .message("更新失败，请稍后再试，或到 moaclab.com 下载最新版本。")
                            .kind(MessageDialogKind::Error)
                            .show(|_| {});
                    }
                });
            });
    });
}
