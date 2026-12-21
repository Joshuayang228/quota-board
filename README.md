# Quota Board

[English](README.en.md) | 简体中文

本地多账号 AI 额度看板，一眼看清 **Google Antigravity** 与 **OpenAI Codex** 的 5 小时 / 每周剩余额度与刷新倒计时。

![Quota Board 全部账号与状态筛选](docs/screenshots/all-light.png)

> **为什么做这个？**  
> 手里有多个 Antigravity / Codex 账号时，既不想装有封号风险的第三方反代或账户池，也不想为了查额度来回退出重登。打开 Quota Board，直接看清哪个号充足、哪个在冷却、还要等多久刷新。

## 界面预览

| Codex 实时查额与一键切换 | 当前使用 · 只看主力账号 |
|---|---|
| ![Codex 实时查额与一键切换](docs/screenshots/codex-dark.png) | ![当前使用聚焦视图](docs/screenshots/current-light.png) |

## 核心功能

- **按服务与状态筛选**：在「当前使用 / 全部 / Antigravity / Codex」间切换，并按「充足 / 可用 / 即将耗尽 / 冷却中」快速过滤。
- **综合排序与实时倒计时**：同时参考 5 小时与每周额度排序（避免 5 小时满血但周额度见底的号排在最前面），实时显示剩余刷新时间，自动识别不同订阅档位。
- **Codex 扩展信息与便捷收录**：支持在应用内通过浏览器直接「添加账号」（不退出当前正在使用的 Codex 账号）并自动续期；卡片底栏展示可用的「限额重置次数」（悬浮查看到期时间）与「点数余额」。
- **托盘常驻与自动更新**：关闭窗口自动收进系统托盘，支持应用内一键下载与静默更新。

## 安全边界与设计取舍

两个平台的风控政策不同，因此刻意采取了隔离策略，所有数据仅保存在本机：

### 1. Google Antigravity：只读同步，不做自动切号
- Google 允许正常登录和退出自己拥有的账号，但严禁账户池类工具；读取凭据库或调用私有接口存在封号风险。
- 本工具**绝不读取、存储或改写**任何 Antigravity 凭据，也不做自动切号与后台轮询；
- 仅在你点击「同步」时，通过官方只读命令 `agy login --status` 与 `agy usage --json` 读取**当前已登录账号**的额度与刷新时间；其余未登录账号在本地按重置时间精准倒计时。

### 2. OpenAI Codex：实时查额、浏览器收录与一键切号
- 点击「添加账号」可在浏览器直接完成新号授权收录，不会退出当前正在使用的 Codex 账号；
- 点击「同步」可实时查询已收录 Codex 账号的剩余额度、重置次数与点数余额（支持访问令牌自动续期，离线时自动回退读取本地会话记录）；
- 切换账号前会自动保存当前 `~/.codex/auth.json`，暂存凭据仅留在本机应用数据目录，绝不上传。切换后重启 Codex 客户端或新开终端即可生效。

## 安装与使用

### 1. 下载桌面版
前往 [Releases](https://github.com/Joshuayang228/quota-board/releases) 下载对应系统的安装包（支持 Windows、macOS、Linux）。

### 2. 准备工作
- **Antigravity**：需安装官方命令行工具 `agy`（装完后与 Antigravity 桌面端自动共享登录态）：
  - **Windows (PowerShell)**：
    ```powershell
    irm https://antigravity.google/cli/install.ps1 | iex
    ```
  - **macOS / Linux**：
    ```bash
    curl -fsSL https://antigravity.google/cli/install.sh | sh
    ```
- **Codex**：在 Codex 客户端或终端 `codex login` 登录过账号即可。

### 3. 收录账号
- **Antigravity**：在官方客户端登录后，回到 Quota Board 点击右上角 **「同步」** 即可自动收录。
- **Codex**：在 Codex 页签点击 **「添加账号」** 完成浏览器授权收录，或在 Codex 客户端登录后点 **「同步」**。

<details>
<summary>开发者：从源码运行与演示模式</summary>

```bash
# 运行本地网页版（需 Python 3.9+）
python server.py

# 使用脱敏数据预览界面（不读写个人数据）
python server.py --demo
```

</details>

## 免责声明

本项目为独立开源个人工具，与 Google、OpenAI 无任何官方关联。页面中用于标识服务的品牌图标版权归各自所有者所有。

## License

[MIT](LICENSE)
