# quota-board

English | [简体中文](README.md)

A calm, restrained, **zero-dependency** local multi-account quota dashboard for **Google Antigravity** and **OpenAI Codex**, showing 5-hour / weekly remaining quotas and live per-second reset countdowns.

Requires only **Python 3.9+** (standard library only, no `npm install` or `pip install`).

## Highlights

- **Focused 3-Tab Layout**:
  - **Current**: Shows only your active Antigravity and Codex accounts at a glance;
  - **Antigravity**: Equal-weight list of all tracked Antigravity accounts, sorted with active first and highest 5-hour quota next;
  - **Codex**: Real-time quota check across all stashed Codex accounts with one-click local switching.
- **Recovery Notifications**: Optional browser desktop notifications (in **Settings**) when a cooling-down quota reaches 100%.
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
- Switching automatically saves your current `~/.codex/auth.json` back into local `data/codex-stash.json` (`0600` on Unix, git-ignored, never uploaded) before swapping. Restart the Codex desktop app or open a new terminal to pick up the switched account.

## Quick Start

### Prerequisites
- **Python 3.9+**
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

### Run
- **Native Desktop App (Tauri 2, with system tray)**: Download from [Releases](https://github.com/Joshuayang228/quota-board/releases) for Windows (`.msi`/`.exe`), macOS (`.dmg`), or Linux (`.AppImage`/`.deb`);
- **From source (Windows)**: Double-click `启动看板.bat` or run `python server.py`
- **From source (macOS / Linux)**:
  ```bash
  chmod +x start.sh && ./start.sh
  ```
- **Preview Demo Mode**:
  ```bash
  python server.py --demo
  ```

Opens `http://127.0.0.1:18765` automatically (loopback-only, with same-origin checks on all `POST` endpoints).

## Disclaimer

This is an independent open-source tool and is not affiliated with Google or OpenAI. Brand icons belong to their respective owners.

## License

[MIT](LICENSE)
