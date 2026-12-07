fn main() {
    // 声明网页可调用的命令，这样 capabilities/remote.json 才能只把它们开放给 moaclab.com。
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "desktop_material",
            "desktop_notify",
            "desktop_set_badge",
            "desktop_window",
            "desktop_open_external",
            "desktop_update_status",
            "desktop_update_check",
            "desktop_update_install",
            "desktop_pick_file",
            "desktop_read_picked_file",
        ]),
    ))
    .expect("failed to run tauri-build");
}
