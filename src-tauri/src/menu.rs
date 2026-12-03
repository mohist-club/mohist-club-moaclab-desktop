//! macOS 菜单栏：应用、编辑、前往、标签页、显示、窗口。前往和标签页的命令交给网页里的桥处理。
//! ⌘1–⌘9（切到第 N 个标签页）和 ⌘⇧[ / ⌘⇧] 不放进菜单，由 bridge.js 在网页里处理。

use tauri::menu::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Runtime};

/// (菜单项 id, 标题, 快捷键)
const GO_ITEMS: &[(&str, &str, &str)] = &[
    ("back", "后退", "CmdOrCtrl+["),
    ("forward", "前进", "CmdOrCtrl+]"),
    ("-", "", ""),
    ("home", "首页", "CmdOrCtrl+Shift+H"),
    ("explore", "探索", ""),
    ("messages", "消息", ""),
    ("notifications", "通知", ""),
    ("profile", "我的主页", ""),
    ("-", "", ""),
    ("search", "搜索", "CmdOrCtrl+K"),
    ("new-topic", "发帖", "CmdOrCtrl+N"),
];

/// 标签页（主题的标签栏处理；没有标签栏时“关闭标签页”关闭窗口）
const TAB_ITEMS: &[(&str, &str, &str)] = &[
    ("close-tab", "关闭标签页", "CmdOrCtrl+W"),
    ("-", "", ""),
    ("next-tab", "显示下一个标签页", "Ctrl+Tab"),
    ("prev-tab", "显示上一个标签页", "Ctrl+Shift+Tab"),
];

fn append_items<R: Runtime>(
    app: &AppHandle<R>,
    menu: &Submenu<R>,
    items: &[(&str, &str, &str)],
) -> tauri::Result<()> {
    for (id, title, accel) in items {
        if *id == "-" {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        } else {
            let accel = if accel.is_empty() { None } else { Some(*accel) };
            menu.append(&MenuItem::with_id(app, *id, *title, true, accel)?)?;
        }
    }
    Ok(())
}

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
    append_items(app, &go, GO_ITEMS)?;
    let tabs = Submenu::new(app, "标签页", true)?;
    append_items(app, &tabs, TAB_ITEMS)?;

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
            // ⌘W 留给“关闭标签页”
            &MenuItem::with_id(app, "close-window", "关闭窗口", true, Some("CmdOrCtrl+Shift+W"))?,
        ],
    )?;

    Menu::with_items(app, &[&app_menu, &edit, &go, &tabs, &view, &window])
}

pub fn handle<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let id = event.id().as_ref();
    if id == "close-window" {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.close();
        }
    } else if id == "reload"
        || id == "toggle-sidebar"
        || GO_ITEMS.iter().chain(TAB_ITEMS).any(|(i, _, _)| *i == id)
    {
        crate::send_command(app, id);
    }
}
