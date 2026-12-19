# quota-board

[English](README.en.md) | 简体中文

一个安静、克制、**纯本地运行**的多账号 AI 额度看板（Tauri 2 原生桌面客户端，亦支持零依赖 Python 源码直跑），用于同时查看 **Google Antigravity** 与 **OpenAI Codex** 的 5 小时 / 每周额度与秒级中文倒计时。

![Quota Board 瓷青浅色主题 · 全部视图](docs/screenshots/all-light.png)

> **为什么做这个？**  
> 手里有多个 Antigravity / Codex 账号时，既不想装带「账户池 / API 反代」封号风险的第三方代理，也不想为了看哪个号还有额度来回退出重登。`quota-board` 严守平台安全边界，本地一键查看全部账号健康度、谁满血、还要多久刷新。

## 界面预览

| 曜石深色 · Codex 一键切换 | 瓷青浅色 · 当前使用聚焦 |
|---|---|
| ![Codex 曜石深色主题](docs/screenshots/codex-dark.png) | ![当前使用聚焦视图](docs/screenshots/current-light.png) |

## 核心特性

- **原生桌面体验（Tauri 2）**：
  - 安装包小巧、零 Python 依赖，支持 **系统托盘常驻**（关闭窗口最小化到托盘，单击随时唤起）；
  - 内置 **签名自动更新**（`tauri-plugin-updater`）：新版本弹窗内一键下载、实时展示进度、自动验签并静默安装重启。
- **左栏切范围，右顶筛状态**：
  - 左侧单栏专注四个范围视图：**当前使用**（仅看主力 1–2 个活跃号）、**全部**（跨服务总览）、**Antigravity**、**Codex**；
  - 右侧顶部内联筛选条严格跟随当前视图统计：**充足（≥50%）/ 可用（20%–49%）/ 即将耗尽（1%–19%）/ 冷却中 / 异常**，点击一键过滤；宽屏 / 全屏自动切 2 列 / 3 列，窄屏自动折叠回顶栏。
- **木桶瓶颈排序与中文倒计时**：
  - 综合 5 小时与每周额度打分，避免「5 小时 100% 但周额度只剩 2%」被误排到满血位；
  - 倒计时以直观的 **`4小时 05分 35秒`** / **`6天 21时 18分 41秒`** 展示，每秒实时刷新；自动识别 Antigravity `Free` 免费档位，不瞎猜未返回字段。
- **满血恢复系统通知**：在左下角「设置」中开启原生桌面通知，冷却倒计时归零自动提醒。
- **四套克制语义主题**：瓷青（浅色默认）、曜石（深色）、松烟（浅色）、绛紫（深色）。
- **脱敏演示模式**：支持 `python server.py --demo` 加载演示数据预览界面，不读写任何个人文件。

## 安全边界与设计取舍（必读）

两个平台的风控策略完全不同，因此本工具刻意采取了**隔离策略**：

### 1. 为什么 Google Antigravity 不支持自动切号？
- **官方红线非常明确**：Google 官方团队公开表态 *「支持登录和退出您拥有的账户，但明确禁止任何提供账户池功能的工具」*；同时社区已多次实锤，**提取 OAuth Token 直连 Google 私有 API（哪怕只查额度不代理推理）属于高危红线**，直接改写 `state.vscdb` / 系统凭据库注入 Token 切号也属于中高风险灰区。
- **本工具的安全实现（低风险安全区）**：
  - **绝不读取、不存储、不改写**任何 Antigravity 凭据或系统钥匙串；
  - **不做自动切号、不做后台轮询**，切号请走官方客户端正常退出并重新登录；
  - 仅在你主动点击「同步」时，调用官方公开只读命令 `agy login --status` 与 `agy usage --json` 读取**当前已登录这一个账号**的额度与精确重置时间；
  - 对于未登录的其他账号，因为没有在使用、额度不会凭空减少，看板通过本地绝对时间戳做秒级倒计时，到点自动恢复 100%——**零外网请求、零 Token 接触，却与实时查看结果完全一致**。

### 2. 为什么 OpenAI Codex 支持实时查额与一键切号？
- Codex 官方登录态本身以标准本地文件 `~/.codex/auth.json` 存储，社区多号切换生态成熟；
- 点击「同步」时，本工具通过 `wham/usage` 查询所有已收录 Codex 账号的实时额度（网络异常时自动回退读取 `~/.codex/sessions/` 本地会话日志）；
- 切换账号前会自动回存当前 `~/.codex/auth.json`（防止丢失 Codex 新刷新的 Token），所有暂存凭据仅保存在本机应用数据目录的 `codex-stash.json`（Unix 下 `0600` 权限，绝不上传）。切换后重启 Codex 客户端或新开终端即可生效。

## 快速开始

### 1. 下载安装（推荐）
前往 [GitHub Releases](https://github.com/Joshuayang228/quota-board/releases) 下载对应平台的原生桌面安装包：
- **Windows**：`.exe`（NSIS 安装包，支持后续应用内一键自动更新）或 `.msi`
- **macOS (Apple Silicon)**：`.dmg`
- **Linux**：`.AppImage` / `.deb` / `.rpm`

### 2. 环境准备
- **Antigravity 用户**：需安装官方 Antigravity CLI（`agy`，装完后与 Antigravity 桌面端自动共享同一登录态，无需单独登录）：
  - **Windows (PowerShell)**：
    ```powershell
    irm https://antigravity.google/cli/install.ps1 | iex
    ```
  - **macOS / Linux**：
    ```bash
    curl -fsSL https://antigravity.google/cli/install.sh | sh
    ```
- **Codex 用户**：使用 **Codex 桌面客户端** 或终端执行 `codex login` 登录过账号即可（登录态保存在 `~/.codex/auth.json`）。

### 3. 添加与管理账号
- **收录 Antigravity 新号**：在官方客户端登录该账号 → 回看板点右上角 **「同步」** 自动建卡；
- **收录 Codex 新号**：在 Codex 客户端或终端 `codex login` 登录该账号 → 回看板点 **「同步」** 自动收录，后续直接在卡片点 **「切换」** 即可一键切号。

### 4. 可选：Python 零依赖源码运行
如果不装桌面端，也可仅用 **Python 3.9+**（无需任何 pip / npm 依赖）直接运行：
```bash
# Windows 直接双击 启动看板.bat，或：
python server.py

# macOS / Linux：
chmod +x start.sh && ./start.sh

# 仅加载脱敏假数据预览界面：
python server.py --demo
```
启动后仅监听本机回环地址 `http://127.0.0.1:18765`（所有 `POST` 请求带同源校验）。

## 免责声明

本项目为独立开源个人工具，与 Google、OpenAI 无任何官方关联。页面中用于标识服务的品牌图标版权归各自所有者所有。

## License

[MIT](LICENSE)
