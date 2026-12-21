# Quota Board

English | [简体中文](README.md)

A local-first multi-account AI quota dashboard for **Google Antigravity** and **OpenAI Codex**, showing 5-hour / weekly remaining quotas and live reset countdowns.

![Quota Board All Accounts and Status Filters](docs/screenshots/all-light.png)

## Screenshots

| Codex Live Quotas & One-Click Switch | Current Active Focus View |
|---|---|
| ![Codex Live Quotas and One-Click Switch](docs/screenshots/codex-dark.png) | ![Current Active Focus View](docs/screenshots/current-light.png) |

## Features

- **Filter by Service & Status**: Switch between Current, All, Antigravity, and Codex, and filter by Abundant, Usable, Critical, or Cooling.
- **Smart Ranking & Live Countdowns**: Ranks accounts using both 5-hour and weekly limits, displays live reset countdowns, and recognizes different subscription tiers.
- **Codex Browser Sign-In & Extras**: Add Codex accounts directly via browser OAuth without signing out your active session, with automatic token refresh plus reset-credit counts (hover for expiry dates) and extra credits balance.
- **System Tray & In-App Updates**: Minimizes quietly to the system tray and supports one-click in-app updates.

## Security & Design Boundaries

Everything stays local on your machine, with distinct safety strategies for each service:

### 1. Google Antigravity: Read-Only Sync, No Auto-Switching
- Google permits signing in and out of accounts you own while prohibiting account-pooling tools; reading credential vaults or calling private APIs carries suspension risk.
- Quota Board **never reads, stores, or modifies** Antigravity credentials, and performs no auto-switching or background polling.
- Only runs the official read-only commands `agy login --status` and `agy usage --json` when you click **Sync**; inactive accounts count down locally to their exact reset time.

### 2. OpenAI Codex: Live Quotas, Browser Sign-In & One-Click Switching
- Click **Add Account** in the Codex tab to authorize an additional OpenAI account in your browser without signing out your active Codex session.
- Clicking **Sync** checks live remaining quotas, available reset credits, and extra points balance (with automatic token renewal, falling back to local session logs when offline).
- Switching automatically backs up your current `~/.codex/auth.json` locally before swapping. Restart Codex or open a new terminal to apply.

## Getting Started

### 1. Download
Get the installer for Windows, macOS, or Linux from [GitHub Releases](https://github.com/Joshuayang228/quota-board/releases).

### 2. Prerequisites
- **Antigravity**: Install the official `agy` CLI (shares your desktop app login automatically):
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
- **Antigravity**: Sign in via the official client, then click **Sync** in Quota Board to record it automatically.
- **Codex**: Click **Add Account** in the Codex tab to sign in via browser, or click **Sync** after signing in through Codex.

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
