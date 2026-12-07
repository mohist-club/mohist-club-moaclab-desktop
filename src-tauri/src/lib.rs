//! Moaclab 桌面客户端：一个加载 https://moaclab.com 的 Tauri 2 壳子。
//!
//! 壳子只做网页做不到的事：窗口外观和控制、菜单与快捷键、系统通知、
//! Dock / 任务栏未读提示、下载、站外链接交给系统浏览器、自动更新（标签栏里的“更新”按钮）。
//! 侧栏和工具栏由 Instagram 主题在「客户端模式」下渲染（见 README）。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::{AppHandle, Manager, Runtime, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::StateFlags;

#[cfg(target_os = "macos")]
mod menu;
mod picker;
mod updater;

pub const HOME: &str = "https://moaclab.com/";
const SITE_HOST: &str = "moaclab.com";
const BRIDGE_JS: &str = include_str!("../inject/bridge.js");

/// 窗口底层用上的材质，告诉网页侧栏能不能做成半透明：
/// "glass"（macOS 26 液态玻璃）、"vibrancy"（macOS 毛玻璃）、"mica"（Windows 11）、"none"。
static MATERIAL: OnceLock<&'static str> = OnceLock::new();

/// 正在走第三方登录（/auth/... → 第三方站点 → 回调）时，临时允许窗口内跳出站。
static AUTH_FLOW: AtomicBool = AtomicBool::new(false);

fn is_site(url: &Url) -> bool {
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|h| h == SITE_HOST || h.ends_with(".moaclab.com"))
}

fn open_external<R: Runtime>(app: &AppHandle<R>, url: &Url) {
    if matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

/// 窗口内导航：站内放行；第三方登录过程中放行；其余交给系统浏览器。
fn allow_navigation<R: Runtime>(app: &AppHandle<R>, url: &Url) -> bool {
    match url.scheme() {
        "about" | "blob" | "data" => return true,
        _ => {}
    }
    if is_site(url) {
        AUTH_FLOW.store(url.path().starts_with("/auth/"), Ordering::Relaxed);
        return true;
    }
    if AUTH_FLOW.load(Ordering::Relaxed) && matches!(url.scheme(), "https" | "http") {
        return true;
    }
    open_external(app, url);
    false
}

fn unique_download_path(dir: PathBuf, name: &str) -> PathBuf {
    let name = if name.is_empty() { "download" } else { name };
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (1..1000)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(candidate)
}

fn bridge_script() -> String {
    let platform = if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    };
    BRIDGE_JS
        .replace("__MOACLAB_PLATFORM__", platform)
        .replace("__MOACLAB_VERSION__", env!("CARGO_PKG_VERSION"))
}

fn build_main_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<WebviewWindow<R>> {
    let nav_app = app.clone();
    let popup_app = app.clone();
    let download_app = app.clone();

    let builder = WebviewWindowBuilder::new(
        app,
        "main",
        WebviewUrl::External(HOME.parse().expect("valid home url")),
    )
    .title("Moaclab")
    // 页面第一次加载完再显示窗口，避免启动时先看到白屏（见 on_page_load 和 setup 里的兜底）
    .visible(false)
    .inner_size(1280.0, 840.0)
    .min_inner_size(900.0, 600.0)
    .initialization_script(bridge_script())
    .zoom_hotkeys_enabled(true)
    // 窗口隐藏或在后台时也不暂停网页：站内实时消息（MessageBus）要一直收，才能弹系统通知
    .background_throttling(BackgroundThrottlingPolicy::Disabled)
    // 让网页自己处理拖入的文件（图纸页「在线预览」、查看器拖入模型）。
    // Tauri 自带的拖放处理会拦住 HTML5 拖放，Windows 上网页收不到 drop。
    .disable_drag_drop_handler()
    .on_page_load(|window, payload| {
        if payload.event() == PageLoadEvent::Finished {
            let _ = window.show();
        }
    })
    .on_navigation(move |url| allow_navigation(&nav_app, url))
    .on_new_window(move |url, _features| {
        // target=_blank / window.open：站内链接在主窗口打开，站外交给浏览器。
        if is_site(&url) {
            if let Some(w) = popup_app.get_webview_window("main") {
                let _ = w.navigate(url);
            }
        } else {
            open_external(&popup_app, &url);
        }
        NewWindowResponse::Deny
    })
    .on_download(move |_webview, event| match event {
        DownloadEvent::Requested { url, destination } => {
            let name = destination
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_string)
                .or_else(|| {
                    url.path_segments()
                        .and_then(|mut s| s.next_back().map(str::to_string))
                })
                .unwrap_or_default();
            if let Ok(dir) = download_app.path().download_dir() {
                *destination = unique_download_path(dir, &name);
            }
            true
        }
        DownloadEvent::Finished { success, .. } => {
            let body = if success { "文件已保存到“下载”文件夹" } else { "下载失败" };
            let _ = download_app
                .notification()
                .builder()
                .title("Moaclab")
                .body(body)
                .show();
            true
        }
        _ => true,
    });

    // 窗口透明，底层铺系统材质（apply_material）；网页在客户端模式下只让侧栏透出来。
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let builder = builder.transparent(true);

    // 暂时只做浅色（Wayne 2026-12-07）：窗口固定浅色外观，玻璃材质不随系统变暗，
    // 网页的 prefers-color-scheme 也保持 light。
    let builder = builder.theme(Some(tauri::Theme::Light));

    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(18.0, 28.0));

    // Windows：去掉系统标题栏，由主题画标题栏和窗口按钮（最小化/最大化/关闭）。
    #[cfg(target_os = "windows")]
    let builder = builder.decorations(false).shadow(true);

    builder.build()
}

// ---------- 网页可调用的命令（只对 https://moaclab.com 开放，见 capabilities/remote.json） ----------

/// 给主窗口铺上侧栏材质，记下用上的是哪一种。
fn apply_material<R: Runtime>(window: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    let material = {
        use tauri_plugin_liquid_glass::{GlassMaterialVariant, LiquidGlassConfig, LiquidGlassExt};
        let glass = window.liquid_glass();
        let config = LiquidGlassConfig {
            variant: GlassMaterialVariant::Sidebar,
            ..Default::default()
        };
        match glass.set_effect(window, config) {
            Ok(()) if glass.is_supported() => "glass",
            Ok(()) => "vibrancy",
            Err(_) => "none",
        }
    };
    #[cfg(target_os = "windows")]
    let material = match window_vibrancy::apply_mica(window, None) {
        Ok(()) => "mica",
        // Windows 10 没有 Mica：窗口仍透明，网页保持不透明背景
        Err(_) => "none",
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let material = {
        let _ = window;
        "none"
    };
    let _ = MATERIAL.set(material);
}

#[tauri::command]
fn desktop_material() -> &'static str {
    MATERIAL.get().copied().unwrap_or("none")
}

#[tauri::command]
fn desktop_notify<R: Runtime>(app: AppHandle<R>, title: String, body: String) {
    let _ = app.notification().builder().title(title).body(body).show();
}

#[tauri::command]
fn desktop_set_badge<R: Runtime>(window: tauri::Window<R>, count: i64) {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window.set_badge_count(if count > 0 { Some(count) } else { None });
    }
    #[cfg(target_os = "windows")]
    {
        let _ = window.set_overlay_icon(if count > 0 { Some(badge_dot()) } else { None });
    }
}

/// Windows 任务栏没有数字角标，用一个红点叠加图标表示有未读。
#[cfg(target_os = "windows")]
fn badge_dot() -> tauri::image::Image<'static> {
    const S: u32 = 16;
    let mut rgba = Vec::with_capacity((S * S * 4) as usize);
    let c = (S as f32 - 1.0) / 2.0;
    for y in 0..S {
        for x in 0..S {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let a = ((c + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
            rgba.extend_from_slice(&[0xFF, 0x3B, 0x30, a]);
        }
    }
    tauri::image::Image::new_owned(rgba, S, S)
}

#[tauri::command]
fn desktop_window<R: Runtime>(window: tauri::Window<R>, action: String) {
    let _ = match action.as_str() {
        "minimize" => window.minimize(),
        "toggle-maximize" => match window.is_maximized() {
            Ok(true) => window.unmaximize(),
            _ => window.maximize(),
        },
        "toggle-fullscreen" => {
            let full = window.is_fullscreen().unwrap_or(false);
            window.set_fullscreen(!full)
        }
        "close" => window.close(),
        _ => Ok(()),
    };
}

#[tauri::command]
fn desktop_open_external<R: Runtime>(app: AppHandle<R>, url: String) {
    if let Ok(url) = Url::parse(&url) {
        open_external(&app, &url);
    }
}

/// 把菜单或快捷键命令交给网页里的桥（inject/bridge.js）处理。
pub fn send_command<R: Runtime>(app: &AppHandle<R>, command: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let js = format!(
            "window.moaclabDesktop && window.moaclabDesktop.command({})",
            serde_json::to_string(command).unwrap_or_default()
        );
        let _ = w.eval(js);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // macOS 用系统菜单栏放导航和快捷键；Windows 没有菜单栏，快捷键由 bridge.js 处理。
    #[cfg(target_os = "macos")]
    let builder = builder.menu(menu::build).on_menu_event(menu::handle);

    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_plugin_liquid_glass::init());

    builder
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        // 记住窗口大小和位置，但不恢复“显示”状态：窗口在页面加载完后才显示
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::all() & !StateFlags::VISIBLE)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            desktop_material,
            desktop_notify,
            desktop_set_badge,
            desktop_window,
            desktop_open_external,
            updater::desktop_update_status,
            updater::desktop_update_check,
            updater::desktop_update_install,
            picker::desktop_pick_file,
            picker::desktop_read_picked_file
        ])
        .manage(picker::PickedFile::default())
        .setup(|app| {
            let window = build_main_window(app.handle())?;
            apply_material(&window);
            // 网络慢或打不开时也不要一直不显示窗口
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(4));
                let _ = window.show();
            });
            updater::check_in_background(app.handle().clone());
            Ok(())
        })
        // macOS：关窗口（⌘W 关到最后一个标签、⌘⇧W、红灯）只隐藏窗口，客户端继续在后台运行、
        // 继续弹系统通知；点 Dock 图标再显示。只有 ⌘Q（或 Dock 里的“退出”）才真正退出。
        .on_window_event(|window, event| {
            #[cfg(target_os = "macos")]
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    // 全屏时直接隐藏会留下一个黑色的空桌面，先退出全屏
                    if window.is_fullscreen().unwrap_or(false) {
                        let _ = window.set_fullscreen(false);
                    }
                    let _ = window.hide();
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (window, event);
        })
        .build(tauri::generate_context!())
        .expect("error while building Moaclab")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                show_main(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}

/// 把主窗口拿回前台（点 Dock 图标、再次打开客户端时）。
fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}
