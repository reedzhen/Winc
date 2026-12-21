# Winc macOS 原生多项目标签页（社区增量 Fork 指南）

> **English Summary**: This is an unofficial community fork of **[DEEIX-AI/Winc](https://github.com/DEEIX-AI/Winc)** ([winc.si](https://winc.si)), built on upstream `main` and licensed under `GPL-3.0-or-later`. It adds macOS native multi-project window tabs (AppKit `NSWindowTabGroup`), Window menu tabbing actions, "Open Folder in New Project Tab...", and automatic tab group restoration on relaunch. Prebuilt macOS `.dmg` releases are available in [Releases](https://github.com/reedzhen/Winc/releases) (ad-hoc signed; run `xattr -dr com.apple.quarantine /Applications/winc.app` on first launch). If you do not need macOS project tabs, please download the official version from [DEEIX-AI/Winc](https://github.com/DEEIX-AI/Winc).

---

## 原项目致谢与开源协议声明

本仓库并非原创项目，而是基于开源编辑器 **[DEEIX-AI/Winc](https://github.com/DEEIX-AI/Winc)**（官网：[winc.si](https://winc.si)）的 `main` 稳定发布分支创建的增量 Fork。

- **版权与致谢**：Winc 的核心架构、界面引擎（CPUI）及绝大部分代码均由 DEEIX-AI 原作者团队创作，完整版权与荣誉归原作者所有。
- **开源协议**：本仓库严格遵循原项目的 `GPL-3.0-or-later` 协议，完整保留上游 `LICENSE` 与 `NOTICE` 文件，并在打包后的应用包 `Contents/Resources/` 中一并分发。
- **维护原因与分支边界**：日常开发中经常需要同时维护前后端、基础库与业务服务等多个项目，把多个独立项目收进同一个窗口通过顶部 Tab 切换（同时保留各自独立的文件树、编辑标签与终端）属于高频刚需。尊重原作者出于产品定位暂不计划在官方核心版本中加入顶部多项目标签页切换的决定（见原仓库 #785 / #729 / #2364），本分支仅在 `feat/macos-project-tabs` 上维护极简的 macOS 多项目标签页增量改动，`main` 分支会持续跟进并与 `upstream/main` 稳定版保持同步更新。如无此需求，强烈建议直接前往 [DEEIX-AI/Winc](https://github.com/DEEIX-AI/Winc) 下载官方原版并给原作者点 Star 支持。

---

## 新增功能说明

### 1. macOS 原生顶部多项目标签页

基于 AppKit 原生 `NSWindow` / `NSWindowTabGroup` 实现多项目聚合：

- **多项目独立隔离**：每个顶部项目标签页底层仍是独立的项目窗口，各自保持独立的文件树、编辑标签、未保存状态、Git 状态、LSP 与终端会话。
- **外观自动切换**：
  - 合并为多项目标签组时，自动切换为系统标题栏与原生顶部项目标签栏，同时折叠 Winc 顶栏左侧的红绿灯留白，保持窗口外框尺寸不跳动。
  - 将标签页拖出或关闭到仅剩单个项目窗口时，自动还原 Winc 默认的无边框透明顶栏与自定义红绿灯居中布局。
- **隔离非项目窗口**：「设置」窗口与一次性独立窗口明确禁用窗口标签化，点击「合并所有窗口」时绝不会误合并设置窗口。

### 2. 「窗口」菜单新增操作

在 macOS 系统菜单栏的「窗口」菜单中新增以下原生多项目标签操作（支持中英文界面动态切换）：

- **合并所有窗口**：将当前全部可见的项目编辑窗口合并到同一个顶部标签组。
- **将标签页移到新窗口**：将当前活跃的项目标签拆分为独立窗口。
- **显示上一个标签页** / **显示下一个标签页**：在当前标签组的多个项目间快速循环切换。

### 3. 在新项目标签中打开目录

- 在菜单栏「文件」菜单（位于「打开目录…」下方）与命令面板中新增 **「在新项目标签中打开目录…」**（动作 `OpenFolderInNewTab`）。
- 通过常规方式打开新目录并弹出打开位置询问框时，macOS 上会额外提供 **「新项目标签」** 选项。
- 若目标目录已在另一个窗口中打开，会直接聚焦已有窗口，避免重复打开同一项目。

### 4. 重启后自动恢复上次合并的标签组

- 运行期间与退出 Winc 时，会自动记录当前多项目标签组的成员路径与顺序，并以可选字段 `tabGroups` 保存至 `~/Library/Application Support/winc/state.json`。
- `tabGroups` 仅在存在多项目标签组时写入，且缺失或为空时默认忽略，与官方版 `state.json` 保持双向兼容。
- 下次重启 Winc（且开启「重新打开上次的窗口」语义）时，自动按原顺序重新合并上次的标签组并聚焦上次活跃的项目标签；若组内某个目录已被移动或删除，会自动跳过并平滑降级（剩余不足 2 个项目时自动恢复为普通独立窗口）。

---

## 下载与安装说明

### 1. 从 GitHub Releases 下载

前往本仓库的 [Releases](https://github.com/reedzhen/Winc/releases) 页面，按 Mac 芯片架构下载对应的 `.dmg` 安装包：

- **Apple Silicon（M1 / M2 / M3 / M4 等）**：`Winc-<版本>-tabs-macos-arm64.dmg`
- **Intel Mac（x86_64）**：`Winc-<版本>-tabs-macos-x64.dmg`

如需校验安装包完整性，可一并下载 `SHA256SUMS.txt` 并在下载目录执行：

```bash
shasum -a 256 -c SHA256SUMS.txt
```

双击 `.dmg` 后，将 `winc.app` 拖入 `/Applications` 完成安装。

### 2. macOS Gatekeeper 首次打开放行

由于本社区分支由 GitHub Actions 自动编译并进行本地 ad-hoc 签名，未经 Apple Developer ID 公证，首次打开时 macOS 可能提示「无法验证开发者」或「应用已损坏」。请在终端执行以下命令移除隔离属性后再启动：

```bash
xattr -dr com.apple.quarantine /Applications/winc.app
```

### 3. 关于关闭官方应用内自动更新

本分支在本地构建与 GitHub Actions 打包时，**刻意不配置** `WINC_UPDATE_CHANNELS`、`WINC_UPDATE_PUBLIC_KEY` 与 `WINC_UPDATE_PRIVATE_KEY`。因此应用包内虽然保留了上游自带的 `Sparkle.framework`，但 `Info.plist` 中不包含官方更新通道地址，**应用内自动更新默认处于关闭状态**。

这样做是为了防止用户误点「检查更新」后下载官方安装包覆盖本分支，导致多项目顶部标签页功能丢失。后续升级请直接从本仓库 [Releases](https://github.com/reedzhen/Winc/releases) 下载新版本，或使用下文脚本同步上游后重新本地构建。

---

## 本地编译、替换安装与同步上游 `main`

### 环境要求

- macOS（Apple Silicon 或 Intel）
- Xcode Command Line Tools（`xcode-select --install`）
- Rust 工具链（推荐通过 [rustup](https://rustup.rs) 安装；进入仓库目录执行 `cargo` 时，`rustup` 会按 `rust-toolchain.toml` 自动安装对应版本与 `rustfmt` / `clippy` 组件）

仓库内置脚本 `scripts/sync-and-build-macos.sh` 已自动将 `$HOME/.cargo/bin` 加入 `PATH`，并提供三个子命令：

### 1. 仅编译与打包（不替换系统应用）

```bash
./scripts/sync-and-build-macos.sh build
```

执行 `cargo xtask app`，编译 Release 版主程序与 `winc-pty` 并打包至 `target/release/bundle/winc.app`，完成后输出版本号与 `.app` 路径。

### 2. 编译并安全替换 `/Applications/winc.app`

```bash
./scripts/sync-and-build-macos.sh install
```

行为说明：

- 先执行 `build`（若已有最新构建，可加 `--no-build` 跳过编译）。
- 若检测到 Winc 正在运行，会在终端提示确认优雅退出（也可传 `--force-quit` 自动请求退出；不会强杀未保存进程）。
- 若 `/Applications/winc.app` 已存在，会先用 `ditto` 自动备份至 `/tmp/winc.app.backup.<时间戳>` 并打印一键回滚命令，然后再安全替换并校验签名。

### 3. 一键同步上游 `main`、rebase 并验证构建

首次使用前请确认已添加上游远程仓库：

```bash
git remote add upstream https://github.com/DEEIX-AI/Winc.git
```

日常同步上游更新：

```bash
# 仅同步、检查并构建到 target/release/bundle/winc.app
./scripts/sync-and-build-macos.sh sync

# 同步、检查、构建并自动备份替换 /Applications/winc.app
./scripts/sync-and-build-macos.sh sync --install
```

`sync` 会依次执行：

1. `git fetch upstream --tags`
2. 将本地 `main` 快进（`--ff-only`）对齐 `upstream/main`
3. 将 `feat/macos-project-tabs` rebase 到最新 `main`（如遇代码冲突立即安全停止并提示处理，不破坏工作区）
4. 依次运行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings` 与 `cargo test -p winc-config`
5. 执行 `build`（传入 `--install` 时同时备份并替换 `/Applications/winc.app`）

---

## GitHub Actions 云端打包与发版说明

本仓库新增独立的 `.github/workflows/fork-macos-release.yml`（不改动上游任何 workflow 文件，且通过 `if: github.repository != 'DEEIX-AI/Winc'` 确保绝不会在上游仓库意外触发），支持三种触发方式：

- **推送 `feat/macos-project-tabs` 分支**：在 `macos-26` 上构建 `arm64` `.dmg` 并上传至 Actions Artifacts 供快速下载测试，**不会**创建 Release。
- **手动触发（`workflow_dispatch`）**：可在 GitHub Actions 页面手动运行；默认 `publish_release=false` 仅生成测试 Artifact，勾选 `publish_release=true`（可选填写 `release_tag`，默认 `tabs-v<VERSION>`）时构建 `arm64` + `x64` 双架构并发布 Release。
- **推送 `tabs-v*` 标签（推荐发版方式）**：并行构建 `arm64` 与 `x64` 双架构 `.dmg`，校验签名与 Sparkle 更新关闭状态，自动生成 `SHA256SUMS.txt` 并发布 GitHub Release。

本地同步并验证通过后，按以下命令即可触发云端自动发版：

```bash
git push --force-with-lease origin feat/macos-project-tabs
git tag "tabs-v$(cat VERSION)"
git push origin "tabs-v$(cat VERSION)"
```
