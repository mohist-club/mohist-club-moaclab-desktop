# Moaclab 桌面客户端

moaclab.com 的 macOS 与 Windows 客户端，用 [Tauri 2](https://tauri.app) 做的轻量壳子：窗口里加载的就是 https://moaclab.com ，网站更新客户端不用重新发版。

**当前版本：0.2.1**

## 客户端和网页的分工

| 部分 | 负责方 |
| --- | --- |
| 窗口外观（macOS 红绿灯嵌进侧栏、Windows 自绘标题栏）、菜单栏、快捷键 | 本仓库 |
| 系统通知、Dock 角标 / 任务栏红点、下载到“下载”文件夹、站外链接用浏览器打开 | 本仓库 |
| 自动更新（启动后检查，询问后下载并重启） | 本仓库 |
| 客户端侧栏和工具栏（首页、探索、消息、通知、工作室、板块、工具、搜索、发帖） | `discourse-moaclab-instagram-theme` 的客户端模式 |

客户端在页面加载前注入 [`src-tauri/inject/bridge.js`](src-tauri/inject/bridge.js)：给 `<html>` 加上 `moaclab-desktop` 和 `moaclab-desktop--macos` / `--windows` 类，并提供 `window.moaclabDesktop`：

| 成员 | 作用 |
| --- | --- |
| `platform`、`version` | `"macos"` / `"windows"`，客户端版本号 |
| `material` | 窗口底层材质（0.2.0 起）：`"glass"`（macOS 26 液态玻璃）、`"vibrancy"`（macOS 11–25 毛玻璃）、`"mica"`（Windows 11）、`"none"`。同时写在 `html[data-moaclab-material]` 上，主题据此把侧栏做成半透明、内容区保持不透明 |
| `minimize()`、`toggleMaximize()`、`toggleFullscreen()`、`close()` | 窗口控制（Windows 标题栏按钮用） |
| `notify(title, body)` | 系统通知 |
| `setBadge(count)` | 未读数（调用后不再从页面标题推断） |
| `openExternal(url)` | 用系统浏览器打开 |
| `update`、`checkUpdate()`、`installUpdate()` | 有新版本时 `update` 为版本号（变化时派发 `moaclab-desktop:update` 事件）；`checkUpdate()` 马上检查一次，返回新版本号或 `null`（主题的刷新按钮用）；`installUpdate()` 下载安装并重启。启动时也会检查，不弹窗 |
| `pickFile({ title, label, extensions })` | 带格式过滤的系统选文件窗口（0.1.10 起可用，0.1.9 读出的内容有误；macOS 上网页自己的选文件窗口不认 `accept`，CAD Viewer 的「从电脑选择」和「打开模型」用它）。返回 `File`，取消为 `null`；格式不对或超过 512 MB 时 reject。网页只能读用户刚选的那个文件，读一次就作废 |
| `command(name)` | 执行导航命令 |

菜单和快捷键触发时，页面上会收到可取消的 `moaclab-desktop:command` 事件（`event.detail.command` 为 `back`、`forward`、`reload`、`home`、`explore`、`messages`、`notifications`、`profile`、`search`、`new-topic`、`toggle-sidebar`，以及标签页的 `close-tab`、`next-tab`、`prev-tab`、`select-tab-1`…`select-tab-9`）。主题处理了就调用 `preventDefault()`，否则由 bridge.js 兜底（`close-tab` 兜底为关闭窗口）。窗口拖动区域用 Tauri 的 `data-tauri-drag-region`（子元素也能拖：`="deep"`）。

这些能力只开放给 `https://moaclab.com/*`，见 [`src-tauri/capabilities/remote.json`](src-tauri/capabilities/remote.json)。

### 快捷键

| | macOS | Windows |
| --- | --- | --- |
| 后退 / 前进 | ⌘[ / ⌘] | Alt+← / Alt+→ |
| 刷新 | ⌘R | Ctrl+R 或 F5 |
| 首页 | ⌘⇧H | |
| 关闭标签页（只剩首页时关闭窗口） | ⌘W | Ctrl+W |
| 下一个 / 上一个标签页 | ⌃Tab / ⌃⇧Tab，或 ⌘⇧] / ⌘⇧[ | Ctrl+Tab / Ctrl+Shift+Tab，或 Ctrl+Shift+] / [ |
| 切到第 1–9 个标签页 | ⌘1–⌘9 | Ctrl+1–Ctrl+9 |
| 关闭窗口（客户端继续在后台运行，点 Dock 图标恢复） | ⌘⇧W | |
| 退出客户端 | ⌘Q | 关闭窗口 |
| 搜索 / 发帖 | ⌘K / ⌘N | Ctrl+K / Ctrl+N |
| 显示/隐藏侧栏 | ⌘\\ | Ctrl+\\ |
| 缩放 | ⌘+ / ⌘- / ⌘0 | Ctrl+ / Ctrl- / Ctrl+0 |

## 开发

需要 Node.js 22、Rust stable，以及 Tauri 的[系统依赖](https://tauri.app/start/prerequisites/)。

```sh
npm ci
npm run dev      # 打开客户端窗口，加载线上 moaclab.com
npm run build    # 在当前系统上打包
```

图标源文件在 `icons/`，按 VI v2.0 彩色图标（白底、彩色键帽、浅灰描边，图标宽占边长约 80%，源文件 `logo/v5/moaclab-icon-512-color.svg`）：`app-icon.svg`（macOS 圆角方形，带留白和阴影）和 `app-icon-windows.svg`（Windows 铺满）。改了图标后：

```sh
npx tauri icon icons/app-icon.png -o src-tauri/icons
npx tauri icon icons/app-icon-windows.png -o /tmp/win-icons && cp /tmp/win-icons/icon.ico src-tauri/icons/
rm -rf src-tauri/icons/android src-tauri/icons/ios
```

## 发布

1. 改 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 里的版本号，和 README 的「当前版本」，走 PR 合并。
2. Actions → **Release** → Run workflow。直接发布 Release，含 macOS `.dmg`（Intel 和 Apple 芯片通用）、Windows `-setup.exe` 和自动更新用的 `latest.json`。
3. 已安装的客户端下次启动会提示更新。发版前先用 PR 构建（Build 工作流的产物）实测。

### 需要的 secret

| Secret | 必需 | 说明 |
| --- | --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | 是 | 自动更新签名私钥。公钥在 `tauri.conf.json` 的 `plugins.updater.pubkey`。私钥丢了，已安装的客户端就收不到更新，只能让用户手动重装 |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 否 | 私钥密码（当前私钥没有密码） |
| `APPLE_CERTIFICATE`、`APPLE_CERTIFICATE_PASSWORD`、`APPLE_SIGNING_IDENTITY` | 否 | Developer ID Application 证书（base64 的 .p12）、密码、证书名称 |
| `APPLE_ID`、`APPLE_PASSWORD`、`APPLE_TEAM_ID` | 否 | 公证用的 Apple ID、App 专用密码、团队 ID |

没有 Apple 证书时，macOS 版只做临时签名，用户第一次打开会被拦截，需要在“系统设置 → 隐私与安全性”里点“仍要打开”。Windows 版没有代码签名，SmartScreen 会提示“未知发布者”，点“更多信息 → 仍要运行”。

## 已知限制

- macOS 上关闭窗口不会退出客户端：窗口隐藏，站内实时消息照常弹系统通知、更新 Dock 角标，点 Dock 图标恢复窗口；⌘Q 才退出。Windows 上关闭窗口就是退出。
- 点击系统通知只会把客户端切到前台，不会跳到对应帖子；窗口已关闭时要再点一下 Dock 图标。
- 客户端完全退出后收不到通知（没有接入系统推送服务）。
- 断网时窗口显示系统的加载失败页，联网后按刷新即可。
- 只做浅色（0.2.1 起）：窗口固定浅色外观，系统切到深色模式时玻璃和网页仍是浅色。
- 侧栏玻璃（0.2.0 起）：macOS 26 的液态玻璃来自 [tauri-plugin-liquid-glass](https://github.com/hkandala/tauri-plugin-liquid-glass)，调用苹果私有的 `NSGlassEffectView`，因此不能上架 Mac App Store，系统更新后也可能失效（失效时退回毛玻璃）。透明窗口需要 Tauri 的 `macos-private-api`。Windows 10 没有 Mica，侧栏保持不透明。
