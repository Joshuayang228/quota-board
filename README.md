# quota-board

[English](README.en.md) | 简体中文

一个安静、克制、**零第三方依赖**的本地多账号 AI 额度看板，用于同时查看 **Google Antigravity** 与 **OpenAI Codex** 的 5 小时 / 每周额度与秒级刷新倒计时。

> **为什么做这个？**  
> 手里有多个 Antigravity / Codex 账号时，既不想装带「账户池 / API 反代」封号风险的第三方代理，也不想为了看哪个号还有额度来回退出重登。`quota-board` 仅依赖 Python 3.9+ 标准库，不装任何 npm / pip 包，双击即可在浏览器运行。

## 核心特性

- **三 Tab 一屏一重心**：
  - **当前使用**：一屏只看当前正在使用的 Antigravity 与 Codex 主力账号，3 秒掌握剩余额度与冷却状态；
  - **Antigravity**：平等展示所有已收录的 Antigravity 账号，当前号置顶、其余按 5 小时剩余额度自动排序；
  - **Codex**：实时查看全部已收录 Codex 账号额度，支持一键本地切换。
- **满血恢复通知**：在右上角「设置」里可选开启浏览器桌面通知，冷却倒计时归零自动提醒。
- **四套克制语义主题**：内置瓷青（默认浅色）、曜石（深色）、松烟（浅色）、绛紫（深色）。
- **演示模式**：支持 `python server.py --demo` 加载脱敏假数据体验界面，不改动任何本地文件。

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
- 切换账号前会自动回存当前 `~/.codex/auth.json`（防止丢失 Codex 新刷新的 Token），所有暂存凭据仅保存在本机 `data/codex-stash.json`（Unix 下 `0600` 权限，已在 `.gitignore` 中忽略、绝不上传）。切换后重启 Codex 客户端或新开终端即可生效。

## 快速开始

### 1. 环境准备
- **Python 3.9+**（无需安装任何第三方依赖）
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

### 2. 启动看板
- **Tauri 2 原生桌面客户端（推荐，支持系统托盘常驻）**：前往 [Releases](https://github.com/Joshuayang228/quota-board/releases) 下载对应平台的原生安装包（Windows `.msi` / `.exe`、macOS `.dmg`、Linux `.AppImage` / `.deb`）；
- **源码运行（Windows）**：直接双击 `启动看板.bat`，或命令行运行 `python server.py`
- **源码运行（macOS / Linux）**：
  ```bash
  chmod +x start.sh && ./start.sh
  ```
- **仅预览演示界面（不读写个人数据）**：
  ```bash
  python server.py --demo
  ```

启动后自动打开 `http://127.0.0.1:18765`（仅监听本机回环地址，所有 `POST` 请求带同源校验）。

### 3. 添加与管理账号
- **收录 Antigravity 新号**：在官方客户端登录该账号 → 回看板点右上角 **「同步」** 自动建卡；
- **收录 Codex 新号**：在 Codex 客户端或终端 `codex login` 登录该账号 → 回看板点 **「同步」** 自动收录，后续在 `Codex` 页签点「切换」即可一键切号。

## 免责声明

本项目为独立开源个人工具，与 Google、OpenAI 无任何官方关联。页面中用于标识服务的品牌图标版权归各自所有者所有。

## License

[MIT](LICENSE)
