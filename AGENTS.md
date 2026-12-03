# moaclab-desktop

moaclab.com 的 macOS / Windows 桌面客户端（Tauri 2），加载线上站点。见 README 的分工表：侧栏和工具栏在 `discourse-moaclab-instagram-theme` 的客户端模式里，本仓库只做壳子。

## 约定

- 壳子不放网站内容和业务逻辑；界面改动优先在主题里做。
- `src-tauri/capabilities/remote.json` 决定网站能调用哪些原生能力。新增命令要同时加到 `build.rs` 的 `AppManifest`、`remote.json`、README 的接口表，并且只开放给 `https://moaclab.com/*`。
- `inject/bridge.js` 每个页面都会运行，保持无依赖、可重复执行。
- 改版本号时同步 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 和 README。
- 不提交签名私钥、证书或密码，它们只放在 GitHub secret 里。
- 不新增依赖，确有需要先问。

## 检查

```sh
npm ci
cd src-tauri && cargo build
```

CI（`.github/workflows/build.yml`）在 macOS 和 Windows 上各打一次包。

## 发布

从 `main` 开分支，走 PR，合并由仓库所有者决定。发布用 Actions 里的 Release 工作流，直接发布 Release，已安装的客户端会收到更新。2026-12-03 起所有者授权：改动合并后可直接运行 Release 工作流发版。
