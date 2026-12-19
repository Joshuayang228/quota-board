# Quota Board

English | [简体中文](README.md)

A calm, local-first multi-account AI quota dashboard for tracking **Google Antigravity** and **OpenAI Codex** 5-hour / weekly remaining quotas and live per-second reset countdowns.

![Quota Board Porcelain Blue Light Theme - All View](docs/screenshots/all-light.png)

## Screenshots

| Yao Stone Dark · Codex One-Click Switch | Porcelain Blue Light · Current Focus View |
|---|---|
| ![Codex Yao Stone Dark Theme](docs/screenshots/codex-dark.png) | ![Current Active Focus View](docs/screenshots/current-light.png) |

## Features

- **Clear Scope & Instant Filtering**:
  - Switch views on the left: **Current**, **All**, **Antigravity**, and **Codex**;
  - Filter by live status on top: **Abundant (≥50%) / Usable (20%–49%) / Critical (1%–19%) / Cooling**, with counts matching the active view.
- **Smart Ranking & Live Countdowns**:
  - Ranks accounts using both 5-hour and weekly quotas so accounts nearing their weekly cap aren't mistaken for full;
  - Live per-second reset countdowns and automatic detection of Antigravity Free accounts.
- **Desktop Comfort**:
  - Minimizes cleanly to the system tray;
  - Optional desktop notifications when a cooling-down account reaches 100%;
  - One-click signed in-app updates;
  - Four built-in light and dark themes (Porcelain Blue, Yao Stone, Song Smoke, Deep Plum).

## Security & Design Boundaries

Everything stays local on your machine, with distinct safety strategies for each service:

### 1. Google Antigravity: Read-Only Sync, No Auto-Switching
- Google permits signing in and out of accounts you own while prohibiting account-pooling tools; reading credential vaults or calling private APIs carries suspension risk.
- Quota Board **never reads, stores, or modifies** Antigravity credentials, and performs no auto-switching or background polling.
- Only runs the official read-only commands `agy login --status` and `agy usage --json` when you click **Sync**; inactive accounts count down locally to their exact reset time.

### 2. OpenAI Codex: Live Quotas & One-Click Switching
- Clicking **Sync** checks live remaining quotas for all tracked Codex accounts (falling back to local session logs when offline).
- Switching automatically backs up your current `~/.codex/auth.json` locally before swapping. Restart Codex or open a new terminal to apply.

## Getting Started

### 1. Download
Get the installer for Windows, macOS, or Linux from [GitHub Releases](https://github.com/Joshuayang228/quota-board/releases).

### 2. Prerequisites
- **Antigravity**: Install the official `agy` CLI (automatically shares your desktop app login):
  - **Windows (PowerShell)**:
    ```powershell
    irm https://antigravity.google/cli/install.ps1 | iex
    ```
  - **macOS / Linux**:
    ```bash
    curl -fsSL https://antigravity.google/cli/install.sh | sh
    ```
- **Codex**: Sign in via the Codex desktop app or `codex login`.

### 3. Add Accounts
Sign in to an account in the official client, then click **Sync** in Quota Board to record it automatically.

<details>
<summary>Developers: Run from source or demo mode</summary>

```bash
# Run local web view (Python 3.9+)
python server.py

# Preview with anonymized sample data
python server.py --demo
```

</details>

## Disclaimer

This is an independent open-source project and is not affiliated with Google or OpenAI. Brand icons belong to their respective owners.

## License

[MIT](LICENSE)
