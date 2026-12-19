# quota-board

English | [简体中文](README.md)

A calm, restrained, **local-first** multi-account AI quota dashboard (**Tauri 2 native desktop app**, with an optional zero-dependency Python fallback) for tracking **Google Antigravity** and **OpenAI Codex** 5-hour / weekly quotas and live per-second reset countdowns.

![Quota Board Porcelain Blue Light Theme - All View](docs/screenshots/all-light.png)

## Screenshots

| Yao Stone Dark · Codex One-Click Switch | Porcelain Blue Light · Current Focus View |
|---|---|
| ![Codex Yao Stone Dark Theme](docs/screenshots/codex-dark.png) | ![Current Active Focus View](docs/screenshots/current-light.png) |

## Highlights

- **Native Desktop App (Tauri 2)**:
  - Compact native installers with zero Python dependency and **system tray** support (closing minimizes to tray; click tray icon to restore);
  - **Signed In-App Auto-Updater** (`tauri-plugin-updater`): check for updates, download with live progress, verify signatures, and silently install & restart right inside the app.
- **Left Sidebar Scope + Right Inline Health Filter**:
  - Clean single sidebar for 4 scope views: **Current**, **All**, **Antigravity**, and **Codex**;
  - Inline status filter strip dynamically follows the active view: **Abundant (≥50%) / Usable (20%–49%) / Critical (1%–19%) / Cooling / Issue**; responsive 1 / 2 / 3-column grid on wide screens, collapsing cleanly on narrow widths.
- **Bottleneck Health Sorting & Readable Countdowns**:
  - Combines 5-hour and weekly limits so accounts with `100%` 5-hour quota but `2%` weekly quota are ranked accurately;
  - Clear human-readable countdowns updated every second; automatically infers Antigravity `Free` accounts without guessing missing buckets.
- **Native Recovery Notifications**: Optional OS desktop alerts in **Settings** when a cooling-down quota refreshes to 100%.
- **4 Semantic Themes**: Porcelain Blue (light default), Yao Stone (dark), Song Smoke (light), Deep Plum (dark).
- **Demo Mode**: Run `python server.py --demo` to preview with anonymized sample data without touching local files.

## Security & Design Boundaries

Because Google Antigravity and OpenAI Codex have very different enforcement policies, `quota-board` intentionally separates their strategies:

### 1. Why Antigravity Does NOT Support Auto-Switching
- Google explicitly permits signing in and out of accounts you own, while prohibiting account-pooling tools. Extracting OAuth tokens to hit private Google quota APIs or rewriting `state.vscdb` / OS Keychain credentials carries suspension risk.
- **`quota-board` stays strictly in the low-risk safe zone for Antigravity**:
  - **Never reads, stores, or modifies** any Antigravity OAuth tokens or OS credential vaults;
  - **No auto-switching & no background polling** — switch accounts normally via the official Antigravity app;
  - Only runs the official read-only CLI commands `agy login --status` and `agy usage --json` for the **currently signed-in account** when you click **Sync**;
  - Inactive accounts are tracked locally via exact reset timestamps (since inactive accounts are not consumed, local countdowns match live quota with zero extra API calls).

### 2. Why Codex Supports Real-Time Quota & One-Click Switching
- OpenAI Codex stores local auth in `~/.codex/auth.json`.
- Clicking **Sync** queries `wham/usage` for all stashed Codex accounts (falling back to read-only `~/.codex/sessions/` local logs if offline).
- Switching automatically saves your current `~/.codex/auth.json` back into local `codex-stash.json` (`0600` on Unix, never uploaded) before swapping. Restart the Codex desktop app or open a new terminal to pick up the switched account.

## Quick Start

### 1. Download Native App (Recommended)
Download the signed desktop installer from [GitHub Releases](https://github.com/Joshuayang228/quota-board/releases):
- **Windows**: `.exe` (NSIS, supports one-click in-app auto-updates) or `.msi`
- **macOS (Apple Silicon)**: `.dmg`
- **Linux**: `.AppImage` / `.deb` / `.rpm`

### 2. Prerequisites
- **For Antigravity**: Install the official Antigravity CLI (`agy`), which automatically shares your Antigravity desktop login:
  - **Windows (PowerShell)**:
    ```powershell
    irm https://antigravity.google/cli/install.ps1 | iex
    ```
  - **macOS / Linux**:
    ```bash
    curl -fsSL https://antigravity.google/cli/install.sh | sh
    ```
- **For Codex**: Sign in via the **Codex desktop app** or `codex login` in terminal.

### 3. Optional: Run from Source (Python 3.9+, Zero Dependencies)
```bash
# Windows: double-click 启动看板.bat, or:
python server.py

# macOS / Linux:
chmod +x start.sh && ./start.sh

# Preview Demo Mode (anonymized data):
python server.py --demo
```
Listens on `http://127.0.0.1:18765` only (loopback-only with same-origin checks on all `POST` endpoints).

## Disclaimer

This is an independent open-source tool and is not affiliated with Google or OpenAI. Brand icons belong to their respective owners.

## License

[MIT](LICENSE)
