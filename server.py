#!/usr/bin/env python3
"""
Antigravity & Codex 多账号额度看板（纯本地服务）
- 仅监听 127.0.0.1（本机回环地址）
- Antigravity 严格遵循低风险安全区：仅调用官方只读命令 `agy login --status` 与 `agy usage --json`，不碰凭据库、不自动切号
- Codex 支持本地 ~/.codex/auth.json 身份识别、wham/usage 实时查额（失败回退本地会话日志）与多号暂存一键切号
- 账号元数据保存在 data/accounts.json；Codex 本地凭据暂存隔离在 data/codex-stash.json（不随导出备份外泄）
"""

from __future__ import annotations

import base64
import json
import os
import platform
import re
import shutil
import socket
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
import webbrowser
import math
from datetime import datetime, timezone
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlparse

IS_FROZEN = bool(getattr(sys, "frozen", False))
RESOURCE_DIR = Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parent))
BASE_DIR = Path(sys.executable).resolve().parent if IS_FROZEN else Path(__file__).resolve().parent
DATA_DIR = BASE_DIR / "data"
DATA_FILE = DATA_DIR / "accounts.json"
CODEX_STASH_FILE = DATA_DIR / "codex-stash.json"
INDEX_FILE = RESOURCE_DIR / "dist" / "index.html"
ASSETS_DIR = RESOURCE_DIR / "dist" / "assets"
DEFAULT_PORT = 18765
DEMO_MODE = False
APP_VERSION = "0.3.18"
GITHUB_REPO = "Joshuayang228/quota-board"

CHANGELOG = [
    {
        "version": "0.3.18",
        "date": "2026-12-20",
        "items": [
            "重构编辑账号弹窗删除确认：单底栏原地切换（0px 高度跳动），消除双底栏按钮冲突",
        ],
    },
    {
        "version": "0.3.17",
        "date": "2026-12-20",
        "items": [
            "Codex 卡片底栏新增可用「限额重置次数」与「点数余额」展示（为 0 自动隐藏），悬浮重置次数可查看具体到期时间",
        ],
    },
    {
        "version": "0.3.16",
        "date": "2026-12-20",
        "items": [
            "接入 OpenMigo / mrcap-ui 同款主题切换宣纸墨韵羽化扩散与边缘柔光动效",
        ],
    },
    {
        "version": "0.3.15",
        "date": "2026-12-20",
        "items": [
            "系统顶部标题栏随深/浅外观主题自动同步切换",
        ],
    },
    {
        "version": "0.3.14",
        "date": "2026-12-20",
        "items": [
            "Antigravity 付费账号同步默认自动标注为 Pro（Free 升级后自动切为 Pro，手动修改的 Ultra/Team 档位继续保留）",
        ],
    },
    {
        "version": "0.3.13",
        "date": "2026-12-20",
        "items": [
            "按 mrcap-ui 规范重构「设置」弹窗：外观改用单行分段控件、下划线双页签、说明默认折叠并移除通知开关",
            "修复 Antigravity 账号从 Free 升级为付费订阅后仍显示 Free 的问题",
        ],
    },
    {
        "version": "0.3.12",
        "date": "2026-12-19",
        "items": [
            "Codex 页签新增「添加账号」：直接在浏览器完成授权收录，不触发老号退出吊销",
            "新增 Codex 账号自动续期，减少访问令牌自然到期导致的凭据过期",
        ],
    },
    {
        "version": "0.3.11",
        "date": "2026-12-19",
        "items": [
            "修复账号凭据过期后倒计时停止、且非满血额度误显示「当前满血」的问题",
        ],
    },
    {
        "version": "0.3.10",
        "date": "2026-12-19",
        "items": [
            "倒计时改为直观中文「小时 / 分 / 秒」格式，数字 14px 深色加粗、单位 11px 轻灰",
            "侧栏「当前使用」图标更换为极简仪表盘（Gauge）",
            "20%–49% 健康分档更名为「可用」",
        ],
    },
    {
        "version": "0.3.9",
        "date": "2026-12-19",
        "items": [
            "修复切换筛选标签时因纵向滚动条出现/消失导致右侧整体水平偏移 5px 的抖动问题（实现 0.00px 零位移切换）",
        ],
    },
    {
        "version": "0.3.8",
        "date": "2026-12-19",
        "items": [
            "桌面端接入官方 tauri-plugin-updater 签名自动更新：支持应用内直接下载、进度展示与静默安装重启",
            "下载异常时自动保留手动前往 GitHub 下载的兜底入口",
        ],
    },
    {
        "version": "0.3.7",
        "date": "2026-12-19",
        "items": [
            "理顺信息层级：左栏精简为纯范围导航（宽度收紧至 196px），健康分档移至右侧内容区顶部作为内联筛选条，统计数字严格跟随当前视图",
            "「全部 / Antigravity / Codex」统一按健康分档分组与筛选；单分档视图与「当前使用」自动隐藏筛选条，选中单档时隐藏重复分组标题",
            "清理卡片空底栏占位符「—」，并完善倒计时归零后当前筛选分档为空时的兜底恢复入口",
        ],
    },
    {
        "version": "0.3.6",
        "date": "2026-12-19",
        "items": [
            "全新单左侧栏导航布局：集中承接「当前使用 / 全部 / Antigravity / Codex」视图切换与账号计数，「设置」沉至侧栏底部",
            "新增侧栏「额度分档」实时目录：任意视图下直览全池各分档数量，点击一键跳转至「全部」对应分组并平滑定位",
            "补齐四套主题侧栏语义配色，右侧吸顶顶栏聚焦唯一视图标题与主操作「同步」，窄屏（<860px）自动折叠回顶部导航",
        ],
    },
    {
        "version": "0.3.5",
        "date": "2026-12-19",
        "items": [
            "「全部」页签细化健康分档：充足（≥50%）/ 余量偏低（20%–49%）/ 即将耗尽（<20%）/ 冷却中·耗尽 / 异常·未同步",
            "同分账号优先将最快刷新的账号排在前面",
        ],
    },
    {
        "version": "0.2.0",
        "date": "2026-12-19",
        "items": [
            "新增自动检测更新与新版本提示模态框，支持忽略指定版本提醒",
            "设置弹窗升级为「常规 / 关于」双页签，展示当前版本号、手动检查更新与完整更新日志",
            "修复 Windows 同步时控制台黑框闪烁，新增顶部 2px 同步进度条",
        ],
    },
    {
        "version": "0.1.0",
        "date": "2026-12-19",
        "items": [
            "首个开源版本，支持「当前使用 / Antigravity / Codex」三页签聚焦视图",
            "Antigravity 严格只读官方 agy CLI 同步 + 离线秒级倒计时",
            "Codex 支持 wham/usage 实时查额与本地 auth.json 一键切号",
            "内置瓷青 / 曜石 / 松烟 / 绛紫四套语义主题与满血恢复桌面通知",
        ],
    },
]


def _parse_semver(v: str) -> tuple[int, ...]:
    nums = re.findall(r"\d+", str(v or ""))
    return tuple(int(x) for x in nums[:3]) if nums else (0, 0, 0)


def _match_platform_asset(assets: list[dict]) -> str | None:
    sys_name = platform.system().lower()
    if sys_name == "windows":
        needle = "windows"
    elif sys_name == "darwin":
        needle = "macos"
    else:
        needle = "linux"
    for a in assets:
        name = str(a.get("name") or "").lower()
        if needle in name and a.get("browser_download_url"):
            return str(a["browser_download_url"])
    return None


def check_github_update() -> dict:
    """检查 GitHub Releases 最新版本（API 限流时自动回退 releases/latest 重定向，6 秒超时）。"""
    api_url = f"https://api.github.com/repos/{GITHUB_REPO}/releases/latest"
    req = urllib.request.Request(
        api_url,
        headers={
            "User-Agent": f"quota-board/{APP_VERSION}",
            "Accept": "application/vnd.github+json",
        },
        method="GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=6) as resp:
            data = json.loads(resp.read().decode("utf-8", errors="replace"))
        tag = str(data.get("tag_name") or "").strip()
        latest_ver = tag.lstrip("vV") or APP_VERSION
        has_update = _parse_semver(latest_ver) > _parse_semver(APP_VERSION)
        release_url = data.get("html_url") or f"https://github.com/{GITHUB_REPO}/releases"
        download_url = _match_platform_asset(data.get("assets") or []) or release_url
        return {
            "ok": True,
            "currentVersion": APP_VERSION,
            "latestVersion": latest_ver,
            "tagName": tag or f"v{latest_ver}",
            "hasUpdate": has_update,
            "releaseUrl": release_url,
            "downloadUrl": download_url,
            "releaseNotes": (data.get("body") or "").strip(),
            "publishedAt": data.get("published_at") or "",
        }
    except Exception:
        # 回退方案：走 github.com/releases/latest 重定向解析最新 tag（不受 API 限流影响）
        try:
            web_req = urllib.request.Request(
                f"https://github.com/{GITHUB_REPO}/releases/latest",
                headers={"User-Agent": f"quota-board/{APP_VERSION}"},
                method="HEAD",
            )
            with urllib.request.urlopen(web_req, timeout=6) as resp:
                final_url = resp.geturl()
            m = re.search(r"/releases/tag/([^/?#]+)", final_url)
            if not m:
                raise ValueError("未解析到最新 Release 标签")
            tag = m.group(1)
            latest_ver = tag.lstrip("vV") or APP_VERSION
            has_update = _parse_semver(latest_ver) > _parse_semver(APP_VERSION)
            return {
                "ok": True,
                "currentVersion": APP_VERSION,
                "latestVersion": latest_ver,
                "tagName": tag,
                "hasUpdate": has_update,
                "releaseUrl": final_url,
                "downloadUrl": final_url,
                "releaseNotes": "",
                "publishedAt": "",
            }
        except Exception as exc:
            return {
                "ok": False,
                "currentVersion": APP_VERSION,
                "hasUpdate": False,
                "error": str(exc),
            }


def build_demo_data() -> dict:
    now = int(time.time() * 1000)
    hour = 3600 * 1000
    day = 24 * hour
    return {
        "version": 1,
        "updatedAt": now,
        "accounts": [
            {
                "id": "demo-agy-1",
                "email": "alice@example.com",
                "tier": "Google AI Pro",
                "active": True,
                "notes": "主力开发",
                "fiveHourPct": 72,
                "fiveHourResetAt": now + int(3.4 * hour),
                "weeklyPct": 91,
                "weeklyResetAt": now + int(5.8 * day),
                "thirdPartyFiveHourPct": 100,
                "thirdPartyFiveHourResetAt": None,
                "thirdPartyWeeklyPct": 100,
                "thirdPartyWeeklyResetAt": None,
                "lastRecordedAt": now,
            },
            {
                "id": "demo-agy-2",
                "email": "bob@example.com",
                "tier": "Google AI Pro",
                "active": False,
                "notes": "",
                "fiveHourPct": 100,
                "fiveHourResetAt": None,
                "weeklyPct": 96,
                "weeklyResetAt": now + int(6.2 * day),
                "thirdPartyFiveHourPct": 100,
                "thirdPartyFiveHourResetAt": None,
                "thirdPartyWeeklyPct": 100,
                "thirdPartyWeeklyResetAt": None,
                "lastRecordedAt": now,
            },
        ],
        "codexAccounts": [
            {
                "id": "demo-codex-1",
                "email": "dev@example.com",
                "tier": "ChatGPT Plus",
                "active": True,
                "notes": "",
                "fiveHourPct": 0,
                "fiveHourResetAt": now + int(2.6 * hour),
                "weeklyPct": 68,
                "weeklyResetAt": now + int(6.3 * day),
                "creditsBalance": None,
                "resetCreditsExpiresAt": [],
                "lastRecordedAt": now,
                "expired": False,
            },
            {
                "id": "demo-codex-2",
                "email": "work@example.com",
                "tier": "ChatGPT Pro 100",
                "active": False,
                "notes": "团队主力",
                "fiveHourPct": 94,
                "fiveHourResetAt": now + int(4.1 * hour),
                "weeklyPct": 88,
                "weeklyResetAt": now + int(4.9 * day),
                "creditsBalance": 1200,
                "resetCreditsExpiresAt": [
                    datetime.fromtimestamp((now + 9 * day) / 1000, tz=timezone.utc).isoformat(),
                    datetime.fromtimestamp((now + 23 * day) / 1000, tz=timezone.utc).isoformat(),
                ],
                "lastRecordedAt": now,
                "expired": False,
            },
        ],
    }


# ==================== Antigravity (纯官方只读命令) ====================


def find_agy_exe() -> str | None:
    found = shutil.which("agy")
    if found:
        return found
    candidates = []
    if os.name == "nt":
        local_app_data = os.environ.get("LOCALAPPDATA")
        if local_app_data:
            candidates.append(Path(local_app_data) / "agy" / "bin" / "agy.exe")
        candidates.append(Path.home() / "AppData" / "Local" / "agy" / "bin" / "agy.exe")
    else:
        candidates.extend([
            Path.home() / ".local" / "bin" / "agy",
            Path("/usr/local/bin/agy"),
            Path("/opt/homebrew/bin/agy"),
        ])
    for p in candidates:
        if p.exists():
            return str(p)
    return None


def parse_iso_to_ms(iso_str: str | None) -> int | None:
    if not iso_str:
        return None
    try:
        dt = datetime.fromisoformat(iso_str.replace("Z", "+00:00"))
        return int(dt.timestamp() * 1000)
    except Exception:
        return None


def parse_agy_usage_payload(raw_stdout: str) -> dict:
    start = raw_stdout.find("{")
    end = raw_stdout.rfind("}")
    if start == -1 or end == -1 or end <= start:
        raise ValueError("未在 agy 输出中找到有效 JSON")
    payload = json.loads(raw_stdout[start : end + 1])
    if payload.get("status") != "SUCCESS":
        raise ValueError(f"agy 返回状态异常: {payload.get('status')}")

    groups = payload.get("command", {}).get("data", {}).get("groups", [])
    buckets_by_id: dict[str, dict] = {}
    for g in groups:
        for b in g.get("buckets", []):
            bid = b.get("id")
            if bid:
                buckets_by_id[bid] = b

    def extract(bid: str) -> tuple[int | None, int | None]:
        b = buckets_by_id.get(bid)
        if not b:
            return None, None
        frac = b.get("remaining_fraction")
        pct = round(max(0.0, min(1.0, float(frac))) * 100) if frac is not None else None
        reset_ms = parse_iso_to_ms(b.get("reset_time"))
        return pct, reset_ms

    g_w_pct, g_w_reset = extract("gemini-weekly")
    g_5_pct, g_5_reset = extract("gemini-5h")
    tp_w_pct, tp_w_reset = extract("3p-weekly")
    tp_5_pct, tp_5_reset = extract("3p-5h")

    inferred_tier = "Free" if (g_5_pct is None and tp_w_pct is None and tp_5_pct is None) else "Google AI Pro"

    return {
        "weeklyPct": g_w_pct,
        "weeklyResetAt": g_w_reset,
        "fiveHourPct": g_5_pct,
        "fiveHourResetAt": g_5_reset,
        "thirdPartyWeeklyPct": tp_w_pct,
        "thirdPartyWeeklyResetAt": tp_w_reset,
        "thirdPartyFiveHourPct": tp_5_pct,
        "thirdPartyFiveHourResetAt": tp_5_reset,
        "inferredTier": inferred_tier,
    }


def _hidden_subprocess_kwargs() -> dict:
    if os.name != "nt":
        return {}
    si = subprocess.STARTUPINFO()
    si.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    si.wShowWindow = 0  # SW_HIDE
    return {
        "creationflags": getattr(subprocess, "CREATE_NO_WINDOW", 0),
        "startupinfo": si,
    }


def fetch_current_agy_email() -> str | None:
    agy_exe = find_agy_exe()
    if not agy_exe:
        return None
    try:
        proc = subprocess.run(
            [agy_exe, "login", "--status"],
            capture_output=True,
            text=True,
            timeout=8,
            encoding="utf-8",
            errors="replace",
            **_hidden_subprocess_kwargs(),
        )
        if proc.returncode != 0:
            return None
        output = (proc.stdout or "") + "\n" + (proc.stderr or "")
        match = re.search(r"Signed in as\s+([^\s()]+@[^\s()]+)", output, re.IGNORECASE)
        return match.group(1).strip() if match else None
    except Exception:
        return None


def fetch_current_agy_usage() -> dict:
    agy_exe = find_agy_exe()
    if not agy_exe:
        return {
            "ok": False,
            "available": False,
            "error": "未找到官方 agy.exe，请先安装 Antigravity CLI。",
        }

    email = fetch_current_agy_email()
    try:
        proc = subprocess.run(
            [agy_exe, "usage", "--json"],
            capture_output=True,
            text=True,
            timeout=25,
            encoding="utf-8",
            errors="replace",
            **_hidden_subprocess_kwargs(),
        )
        if proc.returncode != 0:
            err_msg = (proc.stderr or proc.stdout or "agy usage 执行失败").strip()
            return {"ok": False, "available": True, "email": email, "error": err_msg}

        parsed = parse_agy_usage_payload(proc.stdout)
        return {"ok": True, "available": True, "email": email, "quota": parsed}
    except subprocess.TimeoutExpired:
        return {"ok": False, "available": True, "email": email, "error": "调用 agy usage 超时，请重试。"}
    except Exception as exc:
        return {"ok": False, "available": True, "email": email, "error": str(exc)}


# ==================== Codex (身份识别 + 实时查额 + 本地 auth.json 暂存切号) ====================


def get_codex_auth_path() -> Path:
    return Path.home() / ".codex" / "auth.json"


def decode_jwt_payload(jwt_str: str) -> dict:
    parts = jwt_str.split(".")
    if len(parts) < 2:
        return {}
    payload_b64 = parts[1]
    pad = "=" * (-len(payload_b64) % 4)
    try:
        raw = base64.urlsafe_b64decode(payload_b64 + pad)
        return json.loads(raw.decode("utf-8", errors="replace"))
    except Exception:
        return {}


def parse_codex_plan_label(plan_type: str | None) -> str:
    if not plan_type:
        return "ChatGPT"
    mapping = {
        "plus": "ChatGPT Plus",
        "pro": "ChatGPT Pro",
        "team": "ChatGPT Team",
        "enterprise": "ChatGPT Enterprise",
        "edu": "ChatGPT Edu",
        "free": "ChatGPT Free",
    }
    return mapping.get(plan_type.strip().lower(), plan_type.strip())


def extract_codex_identity(auth: dict) -> dict | None:
    tokens = auth.get("tokens") if isinstance(auth, dict) else None
    if not isinstance(tokens, dict):
        return None
    access_token = tokens.get("access_token")
    if not access_token:
        return None
    id_token = tokens.get("id_token") or ""
    claims = decode_jwt_payload(id_token) if id_token else {}
    auth_claims = claims.get("https://api.openai.com/auth") or {}

    sub = (claims.get("sub") or "").strip()
    email = (claims.get("email") or "").strip()
    account_id = (
        tokens.get("account_id")
        or auth_claims.get("chatgpt_account_id")
        or ""
    ).strip()
    plan_raw = auth_claims.get("chatgpt_plan_type") or ""
    tier = parse_codex_plan_label(plan_raw)

    key = f"{sub}:{account_id}" if sub else (f"acc:{account_id}" if account_id else f"email:{email}")
    if not key or key.endswith(":"):
        key = key.rstrip(":") or f"codex-{abs(hash(access_token)) % 1000000}"

    return {
        "id": key,
        "email": email or account_id or "OpenAI Codex",
        "accountId": account_id,
        "accessToken": access_token,
        "tier": tier,
    }


def load_codex_stash() -> dict:
    if not CODEX_STASH_FILE.exists():
        return {"version": 1, "entries": {}}
    try:
        with CODEX_STASH_FILE.open("r", encoding="utf-8") as f:
            data = json.load(f)
            if isinstance(data, dict) and isinstance(data.get("entries"), dict):
                return data
    except Exception:
        pass
    return {"version": 1, "entries": {}}


def _chmod_owner_only(path: Path) -> None:
    if os.name != "nt":
        try:
            os.chmod(path, 0o600)
        except OSError:
            pass


def save_codex_stash(stash: dict) -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    tmp = CODEX_STASH_FILE.with_suffix(".json.tmp")
    with tmp.open("w", encoding="utf-8") as f:
        json.dump(stash, f, ensure_ascii=False, indent=2)
    _chmod_owner_only(tmp)
    tmp.replace(CODEX_STASH_FILE)
    _chmod_owner_only(CODEX_STASH_FILE)


def read_live_codex_auth() -> dict | None:
    path = get_codex_auth_path()
    if not path.exists():
        return None
    try:
        with path.open("r", encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return None


def write_live_codex_auth(auth_obj: dict) -> None:
    path = get_codex_auth_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".json.tmp")
    with tmp.open("w", encoding="utf-8") as f:
        json.dump(auth_obj, f, ensure_ascii=False, indent=2)
    _chmod_owner_only(tmp)
    tmp.replace(path)
    _chmod_owner_only(path)


def stash_live_codex_auth() -> dict | None:
    """将当前 ~/.codex/auth.json 安全暂存到本机 data/codex-stash.json，并返回解析后的身份信息。"""
    auth = read_live_codex_auth()
    if not auth:
        return None
    ident = extract_codex_identity(auth)
    if not ident:
        return None
    stash = load_codex_stash()
    stash["entries"][ident["id"]] = {
        "email": ident["email"],
        "accountId": ident["accountId"],
        "tier": ident["tier"],
        "savedAt": int(time.time() * 1000),
        "auth": auth,
    }
    save_codex_stash(stash)
    return ident


def read_codex_session_fallback() -> dict | None:
    """回退方案：纯本地只读扫描 ~/.codex/sessions/**/*.jsonl 中最近一条 rate_limits。"""
    sessions_dir = Path.home() / ".codex" / "sessions"
    if not sessions_dir.exists():
        return None
    jsonl_files = sorted(
        sessions_dir.rglob("*.jsonl"),
        key=lambda p: p.stat().st_mtime,
        reverse=True,
    )[:6]
    for path in jsonl_files:
        try:
            with path.open("r", encoding="utf-8", errors="replace") as f:
                lines = f.readlines()
            for line in reversed(lines):
                if '"rate_limits":{' not in line:
                    continue
                obj = json.loads(line)
                rl = obj.get("payload", {}).get("rate_limits")
                if not isinstance(rl, dict):
                    continue
                primary = rl.get("primary") or {}
                secondary = rl.get("secondary") or {}

                def to_rem(b: dict) -> tuple[int, int | None]:
                    used = b.get("used_percent")
                    if used is None:
                        return 100, None
                    rem = round(max(0.0, min(100.0, 100.0 - float(used))))
                    resets = b.get("resets_at")
                    reset_ms = int(float(resets) * 1000) if (resets and float(used) > 0) else None
                    return rem, reset_ms

                f_pct, f_reset = to_rem(primary)
                w_pct, w_reset = to_rem(secondary)
                return {
                    "fiveHourPct": f_pct,
                    "fiveHourResetAt": f_reset,
                    "weeklyPct": w_pct,
                    "weeklyResetAt": w_reset,
                    "expired": False,
                }
        except Exception:
            continue
    return None


def parse_codex_credits_balance(credits: dict | None) -> float | None:
    if not isinstance(credits, dict):
        return None
    if not credits.get("has_credits") or credits.get("unlimited"):
        return None
    raw = credits.get("balance")
    try:
        bal = float(str(raw).strip()) if isinstance(raw, str) else float(raw)
    except (TypeError, ValueError):
        return None
    return bal if math.isfinite(bal) and bal > 0 else None


def parse_codex_reset_credits(body: dict | None, now_dt: datetime | None = None) -> list[str | None] | None:
    if not isinstance(body, dict):
        return None
    now_utc = now_dt or datetime.now(timezone.utc)
    parsed: list[tuple[datetime | None, str | None]] = []
    for item in body.get("credits") or []:
        if not isinstance(item, dict) or item.get("status") != "available":
            continue
        raw_exp = str(item.get("expires_at") or "").strip()
        if not raw_exp:
            parsed.append((None, None))
            continue
        try:
            dt = datetime.fromisoformat(raw_exp.replace("Z", "+00:00"))
            if dt.tzinfo is None:
                dt = dt.replace(tzinfo=timezone.utc)
            else:
                dt = dt.astimezone(timezone.utc)
            if dt > now_utc:
                parsed.append((dt, dt.isoformat()))
        except Exception:
            parsed.append((None, None))
    parsed.sort(key=lambda pair: (pair[0] is None, pair[0] or datetime.max.replace(tzinfo=timezone.utc)))
    return [iso for _, iso in parsed]


def query_codex_reset_credits(access_token: str, account_id: str | None) -> list[str | None] | None:
    """查询 Codex 可用的限额重置次数，失败静默返回 None，不影响主额度。"""
    headers = {
        "Authorization": f"Bearer {access_token}",
        "User-Agent": "codex-cli",
        "Accept": "application/json",
        "OpenAI-Beta": "codex-1",
    }
    if account_id:
        headers["ChatGPT-Account-Id"] = account_id
    req = urllib.request.Request(
        "https://chatgpt.com/backend-api/wham/rate-limit-reset-credits",
        headers=headers,
        method="GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=8) as resp:
            if not (200 <= resp.status < 300):
                return None
            body = json.loads(resp.read().decode("utf-8", errors="replace"))
        return parse_codex_reset_credits(body)
    except Exception:
        return None


def query_codex_wham_usage(access_token: str, account_id: str | None) -> dict:
    """调用与 Codex CLI 相同的 wham/usage 实时额度端点。"""
    headers = {
        "Authorization": f"Bearer {access_token}",
        "User-Agent": "codex-cli",
        "Accept": "application/json",
    }
    if account_id:
        headers["ChatGPT-Account-Id"] = account_id

    req = urllib.request.Request(
        "https://chatgpt.com/backend-api/wham/usage",
        headers=headers,
        method="GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=15) as resp:
            body = json.loads(resp.read().decode("utf-8", errors="replace"))
    except urllib.error.HTTPError as e:
        if e.code in (401, 403):
            return {"ok": False, "expired": True, "error": f"凭据已过期 (HTTP {e.code})"}
        return {"ok": False, "expired": False, "error": f"接口返回 HTTP {e.code}"}
    except Exception as exc:
        return {"ok": False, "expired": False, "error": f"网络错误: {exc}"}

    rl = body.get("rate_limit") or {}
    windows = [w for w in (rl.get("primary_window"), rl.get("secondary_window")) if isinstance(w, dict)]

    five_pct, five_reset = 100, None
    week_pct, week_reset = 100, None
    for w in windows:
        used = w.get("used_percent")
        if used is None:
            continue
        rem = round(max(0.0, min(100.0, 100.0 - float(used))))
        reset_at = w.get("reset_at")
        reset_ms = int(float(reset_at) * 1000) if (reset_at and float(used) > 0) else None
        secs = int(w.get("limit_window_seconds") or 0)
        if secs <= 86400:
            five_pct, five_reset = rem, reset_ms
        else:
            week_pct, week_reset = rem, reset_ms

    plan_label = parse_codex_plan_label(body.get("plan_type")) if body.get("plan_type") else None
    credits_balance = parse_codex_credits_balance(body.get("credits"))
    return {
        "ok": True,
        "expired": False,
        "planLabel": plan_label,
        "quota": {
            "fiveHourPct": five_pct,
            "fiveHourResetAt": five_reset,
            "weeklyPct": week_pct,
            "weeklyResetAt": week_reset,
            "creditsBalance": credits_balance,
        },
    }


def sync_codex_accounts() -> dict:
    """收录当前 ~/.codex/auth.json 并实时查询所有已暂存 Codex 账号的额度。"""
    live_ident = stash_live_codex_auth()
    live_id = live_ident["id"] if live_ident else None

    stash = load_codex_stash()
    entries = stash.get("entries", {})
    if not entries:
        return {"ok": False, "accounts": [], "error": "未检测到已登录的 Codex 账号（~/.codex/auth.json 不存在）"}

    data = load_data()
    existing_by_id = {a.get("id"): a for a in data.get("codexAccounts", []) if isinstance(a, dict)}
    now_ms = int(time.time() * 1000)
    updated_list = []

    for cid, entry in entries.items():
        auth_obj = entry.get("auth") or {}
        ident = extract_codex_identity(auth_obj)
        prev = existing_by_id.get(cid, {})

        acc = {
            "id": cid,
            "email": (ident["email"] if ident else entry.get("email")) or "OpenAI Codex",
            "tier": prev.get("tier") or (ident["tier"] if ident else entry.get("tier")) or "ChatGPT Plus",
            "notes": prev.get("notes", ""),
            "active": cid == live_id,
            "fiveHourPct": prev.get("fiveHourPct", 100),
            "fiveHourResetAt": prev.get("fiveHourResetAt"),
            "weeklyPct": prev.get("weeklyPct", 100),
            "weeklyResetAt": prev.get("weeklyResetAt"),
            "creditsBalance": prev.get("creditsBalance"),
            "resetCreditsExpiresAt": prev.get("resetCreditsExpiresAt"),
            "lastRecordedAt": prev.get("lastRecordedAt"),
            "expired": False,
        }

        if ident:
            res = query_codex_wham_usage(ident["accessToken"], ident["accountId"])
            if res.get("ok"):
                acc.update(res["quota"])
                reset_credits = query_codex_reset_credits(ident["accessToken"], ident["accountId"])
                if reset_credits is not None:
                    acc["resetCreditsExpiresAt"] = reset_credits
                acc["lastRecordedAt"] = now_ms
                acc["expired"] = False
                if res.get("planLabel") and not prev.get("tierCustomized"):
                    acc["tier"] = res["planLabel"]
            elif res.get("expired"):
                acc["expired"] = True
            elif cid == live_id:
                # 当前活跃号网络失败时回退读取本地会话日志
                fb = read_codex_session_fallback()
                if fb:
                    acc.update(fb)
                    acc["lastRecordedAt"] = now_ms

        updated_list.append(acc)

    # 当前号排在最前面
    updated_list.sort(key=lambda x: (0 if x.get("active") else 1, x.get("email", "")))
    data["codexAccounts"] = updated_list
    save_data(data)
    return {"ok": True, "liveId": live_id, "accounts": updated_list}


def switch_codex_account(target_id: str) -> dict:
    """将目标暂存账号写入 ~/.codex/auth.json（切换前先回存当前登录，防丢新刷新 Token）。"""
    stash_live_codex_auth()
    stash = load_codex_stash()
    entry = stash.get("entries", {}).get(target_id)
    if not entry or not isinstance(entry.get("auth"), dict):
        return {"ok": False, "error": "本地暂存中未找到该 Codex 账号凭据，请先重新登录后同步。"}

    write_live_codex_auth(entry["auth"])

    data = load_data()
    for acc in data.get("codexAccounts", []):
        acc["active"] = acc.get("id") == target_id
    save_data(data)
    return {"ok": True, "activeId": target_id, "email": entry.get("email", "")}


def delete_codex_account(target_id: str) -> dict:
    stash = load_codex_stash()
    if target_id in stash.get("entries", {}):
        del stash["entries"][target_id]
        save_codex_stash(stash)
    data = load_data()
    data["codexAccounts"] = [a for a in data.get("codexAccounts", []) if a.get("id") != target_id]
    save_data(data)
    return {"ok": True}


# ==================== 本地持久化与 HTTP 服务 ====================


def ensure_data_file() -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    if not DATA_FILE.exists():
        save_data({
            "version": 1,
            "updatedAt": int(time.time() * 1000),
            "accounts": [],
            "codexAccounts": [],
        })


def load_data() -> dict:
    ensure_data_file()
    with DATA_FILE.open("r", encoding="utf-8") as f:
        data = json.load(f)
    if "codexAccounts" not in data or not isinstance(data.get("codexAccounts"), list):
        data["codexAccounts"] = []
    return data


def save_data(payload: dict) -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    payload["updatedAt"] = int(time.time() * 1000)
    tmp_file = DATA_FILE.with_suffix(".json.tmp")
    with tmp_file.open("w", encoding="utf-8") as f:
        json.dump(payload, f, ensure_ascii=False, indent=2)
    tmp_file.replace(DATA_FILE)


class QuotaHandler(BaseHTTPRequestHandler):
    def log_message(self, format: str, *args) -> None:
        pass

    def _send_json(self, status: int, body: dict) -> None:
        encoded = json.dumps(body, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(encoded)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(encoded)

    def _send_html(self, path: Path) -> None:
        if not path.exists():
            self.send_error(HTTPStatus.NOT_FOUND, "index.html not found")
            return
        content = path.read_bytes()
        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(content)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(content)

    def _read_json_body(self) -> dict:
        length = int(self.headers.get("Content-Length", "0"))
        raw = self.rfile.read(length) if length > 0 else b"{}"
        return json.loads(raw.decode("utf-8"))

    def do_GET(self) -> None:
        parsed = urlparse(self.path)
        if parsed.path in ("/", "/index.html"):
            self._send_html(INDEX_FILE)
        elif parsed.path == "/assets/antigravity.svg":
            svg_path = ASSETS_DIR / "antigravity.svg"
            if not svg_path.exists():
                self.send_error(HTTPStatus.NOT_FOUND, "Not Found")
                return
            content = svg_path.read_bytes()
            self.send_response(HTTPStatus.OK)
            self.send_header("Content-Type", "image/svg+xml; charset=utf-8")
            self.send_header("Content-Length", str(len(content)))
            self.send_header("Cache-Control", "public, max-age=86400")
            self.end_headers()
            self.wfile.write(content)
        elif parsed.path == "/api/accounts":
            try:
                self._send_json(HTTPStatus.OK, build_demo_data() if DEMO_MODE else load_data())
            except Exception as exc:
                self._send_json(HTTPStatus.INTERNAL_SERVER_ERROR, {"error": str(exc)})
        elif parsed.path == "/api/agy-status":
            agy_exe = find_agy_exe()
            email = fetch_current_agy_email() if agy_exe else None
            self._send_json(HTTPStatus.OK, {"available": bool(agy_exe), "email": email})
        elif parsed.path == "/api/app-info":
            self._send_json(
                HTTPStatus.OK,
                {
                    "version": APP_VERSION,
                    "repo": GITHUB_REPO,
                    "repoUrl": f"https://github.com/{GITHUB_REPO}",
                    "releasesUrl": f"https://github.com/{GITHUB_REPO}/releases",
                    "changelog": CHANGELOG,
                },
            )
        elif parsed.path == "/api/check-update":
            self._send_json(HTTPStatus.OK, check_github_update())
        else:
            self.send_error(HTTPStatus.NOT_FOUND, "Not Found")

    def _is_local_origin(self) -> bool:
        origin = (self.headers.get("Origin") or "").strip()
        if not origin:
            return True
        parsed = urlparse(origin)
        return parsed.hostname in ("127.0.0.1", "localhost")

    def do_POST(self) -> None:
        if not self._is_local_origin():
            self._send_json(HTTPStatus.FORBIDDEN, {"error": "Cross-origin POST blocked"})
            return
        parsed = urlparse(self.path)
        if parsed.path == "/api/accounts":
            try:
                payload = self._read_json_body()
                if not isinstance(payload, dict) or not isinstance(payload.get("accounts"), list):
                    self._send_json(HTTPStatus.BAD_REQUEST, {"error": "Invalid payload format"})
                    return
                save_data(payload)
                self._send_json(HTTPStatus.OK, {"ok": True, "updatedAt": payload["updatedAt"]})
            except Exception as exc:
                self._send_json(HTTPStatus.BAD_REQUEST, {"error": str(exc)})
        elif parsed.path == "/api/agy-sync":
            self._send_json(HTTPStatus.OK, fetch_current_agy_usage())
        elif parsed.path == "/api/codex-sync":
            self._send_json(HTTPStatus.OK, sync_codex_accounts())
        elif parsed.path == "/api/codex-switch":
            try:
                body = self._read_json_body()
                tid = str(body.get("id") or "").strip()
                if not tid:
                    self._send_json(HTTPStatus.BAD_REQUEST, {"error": "Missing id"})
                    return
                self._send_json(HTTPStatus.OK, switch_codex_account(tid))
            except Exception as exc:
                self._send_json(HTTPStatus.BAD_REQUEST, {"error": str(exc)})
        elif parsed.path == "/api/codex-delete":
            try:
                body = self._read_json_body()
                tid = str(body.get("id") or "").strip()
                if not tid:
                    self._send_json(HTTPStatus.BAD_REQUEST, {"error": "Missing id"})
                    return
                self._send_json(HTTPStatus.OK, delete_codex_account(tid))
            except Exception as exc:
                self._send_json(HTTPStatus.BAD_REQUEST, {"error": str(exc)})
        else:
            self.send_error(HTTPStatus.NOT_FOUND, "Not Found")


def pick_port(preferred: int) -> int:
    for port in [preferred] + list(range(preferred + 1, preferred + 20)):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
            try:
                sock.bind(("127.0.0.1", port))
                return port
            except OSError:
                continue
    return 0


def is_already_running(port: int) -> bool:
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/agy-status", timeout=0.6) as resp:
            return resp.status == 200
    except Exception:
        return False


def main() -> None:
    global DEMO_MODE
    DEMO_MODE = "--demo" in sys.argv
    if not DEMO_MODE:
        ensure_data_file()
    no_browser = "--no-browser" in sys.argv
    if not DEMO_MODE and is_already_running(DEFAULT_PORT):
        url = f"http://127.0.0.1:{DEFAULT_PORT}"
        print(f"看板已在运行，直接打开: {url}")
        if not no_browser:
            webbrowser.open(url)
        return

    port = pick_port(DEFAULT_PORT + (1 if DEMO_MODE else 0))
    server = ThreadingHTTPServer(("127.0.0.1", port), QuotaHandler)
    actual_port = server.server_address[1]
    url = f"http://127.0.0.1:{actual_port}"

    print("=" * 56)
    print("  Antigravity & Codex 多账号额度看板")
    print(f"  访问地址: {url}")
    print(f"  本地数据: {DATA_FILE}")
    print("  按 Ctrl+C 停止服务")
    print("=" * 56)

    if not no_browser:
        threading.Timer(0.4, lambda: webbrowser.open(url)).start()

    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\n已停止服务。")
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
