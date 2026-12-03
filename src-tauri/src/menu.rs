//! macOS 菜单栏：应用、编辑、前往、显示、窗口。前往菜单的命令交给网页里的桥处理。

use tauri::menu::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};

/// (菜单项 id, 标题, 快捷键)
const GO_ITEMS: &[(&str, &str, &str)] = &[
    ("back", "后退", "CmdOrCtrl+["),
    ("forward", "前进", "CmdOrCtrl+]"),
    ("-", "", ""),
    ("home", "首页", "CmdOrCtrl+1"),
    ("explore", "探索", "CmdOrCtrl+2"),
    ("messages", "消息", "CmdOrCtrl+3"),
    ("notifications", "通知", "CmdOrCtrl+4"),
    ("profile", "我的主页", "CmdOrCtrl+5"),
    ("-", "", ""),
    ("search", "搜索", "CmdOrCtrl+K"),
    ("new-topic", "发帖", "CmdOrCtrl+N"),
];

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let about = AboutMetadata {
        name: Some("Moaclab".into()),
        website: Some(crate::HOME.into()),
        ..Default::default()
    };
    let app_menu = Submenu::with_items(
        app,
        "Moaclab",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("关于 Moaclab"), Some(about))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, Some("服务"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some("隐藏 Moaclab"))?,
            &PredefinedMenuItem::hide_others(app, Some("隐藏其他"))?,
            &PredefinedMenuItem::show_all(app, Some("全部显示"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, Some("退出 Moaclab"))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "编辑",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("撤销"))?,
            &PredefinedMenuItem::redo(app, Some("重做"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some("剪切"))?,
            &PredefinedMenuItem::copy(app, Some("拷贝"))?,
            &PredefinedMenuItem::paste(app, Some("粘贴"))?,
            &PredefinedMenuItem::select_all(app, Some("全选"))?,
        ],
    )?;

    let go = Submenu::new(app, "前往", true)?;
    for (id, title, accel) in GO_ITEMS {
        if *id == "-" {
            go.append(&PredefinedMenuItem::separator(app)?)?;
        } else {
            go.append(&MenuItem::with_id(app, *id, *title, true, Some(*accel))?)?;
        }
    }

    let view = Submenu::with_items(
        app,
        "显示",
        true,
        &[
            &MenuItem::with_id(
                app,
                "toggle-sidebar",
                "显示/隐藏侧栏",
                true,
                Some("CmdOrCtrl+Backslash"),
            )?,
            &MenuItem::with_id(app, "reload", "刷新", true, Some("CmdOrCtrl+R"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::fullscreen(app, Some("进入全屏幕"))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "窗口",
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some("最小化"))?,
            &PredefinedMenuItem::maximize(app, Some("缩放"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, Some("关闭窗口"))?,
        ],
    )?;

    Menu::with_items(app, &[&app_menu, &edit, &go, &view, &window])
}

pub fn handle<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let id = event.id().as_ref();
    if id == "reload" || id == "toggle-sidebar" || GO_ITEMS.iter().any(|(i, _, _)| *i == id) {
        crate::send_command(app, id);
    }
}
