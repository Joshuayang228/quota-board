# Quota Board

[English](README.en.md) | 简体中文

一个安静、克制的本地多账号 AI 额度看板，用于同时查看 **Google Antigravity** 与 **OpenAI Codex** 的 5 小时 / 每周剩余额度与秒级刷新倒计时。

![Quota Board 瓷青浅色主题 · 全部视图](docs/screenshots/all-light.png)

> **为什么做这个？**  
> 手里有多个 Antigravity / Codex 账号时，既不想装有封号风险的第三方反代或账户池，也不想为了看哪个号还有额度来回退出重登。打开 Quota Board，3 秒看清哪个号满血、哪个在冷却、还要等多久刷新。

## 界面预览

| 曜石深色 · Codex 一键切换 | 瓷青浅色 · 当前使用聚焦 |
|---|---|
| ![Codex 曜石深色主题](docs/screenshots/codex-dark.png) | ![当前使用聚焦视图](docs/screenshots/current-light.png) |

## 核心功能

- **一眼看清全池状态**：
  - 左侧按范围切换：**当前使用**（只看正在用的主力号）、**全部**、**Antigravity**、**Codex**；
  - 右侧顶部按状态一键筛选：**充足（≥50%）/ 可用（20%–49%）/ 即将耗尽（1%–19%）/ 冷却中**，统计数字跟随当前视图变化。
- **按真实可用度排序 & 中文倒计时**：
  - 同时参考 5 小时与每周额度，避免「5 小时满血但周额度见底」的账号排在最前面；
  - 剩余时间以直观的 **`4小时 05分 35秒`** / **`6天 21时 18分 41秒`** 每秒刷新，自动识别 Antigravity 免费档位。
- **常驻桌面，省心提醒**：
  - 关闭窗口自动收进系统托盘，单击随时唤起；
  - 可开启**满血恢复通知**，冷却归零自动弹窗提醒；
  - 有新版本时支持**应用内一键更新**，自动下载校验并重启；
  - 内置瓷青、曜石、松烟、绛紫四套浅/深色主题。

## 安全边界与设计取舍

两个平台的风控政策不同，因此刻意采取了隔离策略，所有数据仅保存在本机：

### 1. Google Antigravity：只读同步，不做自动切号
- Google 允许正常登录和退出自己拥有的账号，但严禁账户池类工具；读取凭据库或调用私有接口存在封号风险。
- 本工具**绝不读取、存储或改写**任何 Antigravity 凭据，也不做自动切号与后台轮询；
- 仅在你点击「同步」时，通过官方只读命令 `agy login --status` 与 `agy usage --json` 读取**当前已登录账号**的额度与刷新时间；其余未登录账号通过本地时间戳精准倒计时，到点自动恢复 100%。

### 2. OpenAI Codex：实时查额与一键切号
- 点击「同步」可实时查询已收录 Codex 账号的剩余额度（离线时自动回退读取本地会话记录）；
- 切换账号前会自动保存当前 `~/.codex/auth.json`，暂存凭据仅留在本机应用数据目录，绝不上传。切换后重启 Codex 客户端或新开终端即可生效。

## 安装与使用

### 1. 下载桌面版
前往 [Releases](https://github.com/Joshuayang228/quota-board/releases) 下载对应系统的安装包（支持 Windows、macOS、Linux），安装后即可直接打开。

### 2. 准备工作
- **Antigravity**：需安装官方命令行工具 `agy`（装完后与 Antigravity 桌面端自动共享登录态，无需单独登录）：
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
在官方客户端登录账号后，回到 Quota Board 点击右上角 **「同步」** 即可自动收录。

<details>
<summary>开发者：从源码运行与演示模式</summary>

```bash
# 直接运行本地网页版（需 Python 3.9+）
python server.py

# 使用脱敏假数据预览界面（不读写个人数据）
python server.py --demo
```

</details>

## 免责声明

本项目为独立开源个人工具，与 Google、OpenAI 无任何官方关联。页面中用于标识服务的品牌图标版权归各自所有者所有。

## License

[MIT](LICENSE)
