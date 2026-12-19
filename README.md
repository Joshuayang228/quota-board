# quota-board

一个安静、克制、**零第三方依赖**的本地多账号 AI 额度看板，用于同时查看 **Google Antigravity** 与 **OpenAI Codex** 的 5 小时 / 每周额度与秒级刷新倒计时。

仅需 Python 3.9+，无需安装任何 npm 或 pip 依赖，双击即可在浏览器运行。

## 设计特性

- **三 Tab 清晰聚焦**：
  - **当前使用**：一屏只看当前正在使用的 Antigravity 与 Codex 主力账号，3 秒掌握剩余额度与冷却状态；
  - **Antigravity**：平等对比所有已收录的 Antigravity 账号，按精确刷新时间戳离线倒计时、到点自动恢复满血；
  - **Codex**：查看全部已收录 Codex 账号的实时额度，支持一键本地切换账号。
- **四套克制语义主题**：内置瓷青（默认浅色）、曜石（深色）、松烟（浅色）、绛紫（深色），零刺眼渐变与冗余装饰。
- **单实例 & 零依赖**：纯 Python 标准库本地 HTTP 服务，仅监听 `127.0.0.1`，POST 请求带本机同源校验。

## 安全边界说明

两个服务采用不同的安全策略，完全透明：

| 服务 | 额度获取方式 | 切号方式 | 凭据处理 |
| :--- | :--- | :--- | :--- |
| **Antigravity** | 仅在点击「同步」时调用官方只读命令 `agy login --status` 与 `agy usage --json` | **不做自动切号**，请走官方客户端正常退出并重新登录 | **零存储、零读取**：不碰系统凭据库、不提取 OAuth Token、不调 Google 私有 API |
| **OpenAI Codex** | 点击「同步」时通过 `wham/usage` 查询各已收录账号实时额度（失败自动回退读 `~/.codex/sessions/` 本地日志） | 支持一键切换本地 `~/.codex/auth.json`（切换前自动回存当前登录，切换后重启 Codex 或新开终端生效） | 凭据仅暂存在本机 `data/codex-stash.json`（Unix 下 `0600` 权限，且**不包含在导出的 JSON 备份中**） |

## 快速开始

### 前置条件
- Python 3.9+
- 如需同步 Antigravity 额度：安装官方 [Antigravity CLI (`agy`)](https://antigravity.google)（与桌面端共享同一登录态）
- 如需同步/切换 Codex 额度：已安装并登录过 OpenAI Codex CLI（存在 `~/.codex/auth.json`）

### 运行
- **Windows**：直接双击 `启动看板.bat`，或命令行运行：
  ```powershell
  python server.py
  ```
- **macOS / Linux**：
  ```bash
  chmod +x start.sh && ./start.sh
  ```

启动后会自动打开 `http://127.0.0.1:18765`。

### 日常使用方式
1. **收录新账号**：
   - Antigravity：在官方客户端正常登录新账号后，回看板点右上角 **「同步」**，自动按邮箱建卡并记录额度与刷新时间；
   - Codex：在终端执行 `codex login` 登录新账号后，回看板点 **「同步」**，自动收录并暂存本地凭据。
2. **数据文件**：
   - 账号列表与快照：`data/accounts.json`
   - Codex 本地暂存凭据：`data/codex-stash.json`（已在 `.gitignore` 中忽略，请勿手动提交到公开仓库）

## 免责声明

本项目为独立开源个人工具，与 Google、OpenAI 无任何官方关联。页面中用于标识服务的品牌图标版权归各自所有者所有。

## License

[MIT](LICENSE)
