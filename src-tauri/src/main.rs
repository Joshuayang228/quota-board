#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::DateTime;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, Theme, WebviewWindow, WindowEvent};
use tauri_plugin_updater::UpdaterExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use url::{form_urlencoded, Url};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_REPO: &str = "Joshuayang228/quota-board";
const CODEX_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const CODEX_OAUTH_TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
const CODEX_OAUTH_REDIRECT_URI: &str = "http://localhost:1455/auth/callback";

static CODEX_OAUTH_CANCEL: OnceLock<tokio::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>> =
    OnceLock::new();

fn codex_oauth_cancel_slot() -> &'static tokio::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>> {
    CODEX_OAUTH_CANCEL.get_or_init(|| tokio::sync::Mutex::new(None))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn data_dir() -> PathBuf {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("quota-board");
    let _ = fs::create_dir_all(&dir);
    migrate_legacy_data(&dir);
    dir
}

fn migrate_legacy_data(target_dir: &Path) {
    let target_acc = target_dir.join("accounts.json");
    if target_acc.exists() {
        return;
    }
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("data"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe.parent() {
            candidates.push(p.join("data"));
        }
    }
    for cand in candidates {
        let src_acc = cand.join("accounts.json");
        if src_acc.exists() {
            let _ = fs::copy(&src_acc, &target_acc);
            let src_stash = cand.join("codex-stash.json");
            if src_stash.exists() {
                let _ = fs::copy(&src_stash, target_dir.join("codex-stash.json"));
            }
            break;
        }
    }
}

fn accounts_file() -> PathBuf {
    data_dir().join("accounts.json")
}

fn codex_stash_file() -> PathBuf {
    data_dir().join("codex-stash.json")
}

fn codex_auth_file() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".codex")
        .join("auth.json")
}

#[cfg(unix)]
fn chmod_owner_only(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn chmod_owner_only(_path: &Path) {}

fn atomic_write_json(path: &Path, val: &Value, private: bool) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(val).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    if private {
        chmod_owner_only(&tmp);
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    if private {
        chmod_owner_only(path);
    }
    Ok(())
}

fn read_accounts_value() -> Value {
    let path = accounts_file();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(mut v) = serde_json::from_str::<Value>(&text) {
            if v.get("accounts").and_then(Value::as_array).is_none() {
                v["accounts"] = json!([]);
            }
            if v.get("codexAccounts").and_then(Value::as_array).is_none() {
                v["codexAccounts"] = json!([]);
            }
            return v;
        }
    }
    let init = json!({
        "version": 1,
        "updatedAt": now_ms(),
        "accounts": [],
        "codexAccounts": []
    });
    let _ = atomic_write_json(&path, &init, false);
    init
}

fn save_accounts_value(mut payload: Value) -> Result<Value, String> {
    if !payload.is_object() {
        return Err("Invalid payload".into());
    }
    let ts = now_ms();
    payload["updatedAt"] = json!(ts);
    atomic_write_json(&accounts_file(), &payload, false)?;
    Ok(json!({ "ok": true, "updatedAt": ts }))
}

// ==================== Antigravity (Official Read-Only CLI) ====================

fn find_agy_exe() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) { "agy.exe" } else { "agy" };
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            let cand = dir.join(exe_name);
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    let mut fallbacks = Vec::new();
    if cfg!(windows) {
        if let Some(local) = dirs::data_local_dir() {
            fallbacks.push(local.join("agy").join("bin").join("agy.exe"));
        }
        if let Some(home) = dirs::home_dir() {
            fallbacks.push(home.join("AppData").join("Local").join("agy").join("bin").join("agy.exe"));
        }
    } else {
        if let Some(home) = dirs::home_dir() {
            fallbacks.push(home.join(".local").join("bin").join("agy"));
        }
        fallbacks.push(PathBuf::from("/usr/local/bin/agy"));
        fallbacks.push(PathBuf::from("/opt/homebrew/bin/agy"));
    }
    fallbacks.into_iter().find(|p| p.exists())
}

async fn run_hidden_command(exe: &Path, args: &[&str], timeout_secs: u64) -> Result<(bool, String, String), String> {
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true");

    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        cmd.env("NoDefaultCurrentDirectoryInExePath", "1");
        if exe
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            // 防止 agy 经 PATH 拉起外部控制台子进程闪黑框
            cmd.env("PATH", "");
        }
    }

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), cmd.output())
        .await
        .map_err(|_| "命令执行超时".to_string())?
        .map_err(|e| e.to_string())?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    Ok((output.status.success(), stdout, stderr))
}

fn parse_iso_to_ms(iso: Option<&str>) -> Option<i64> {
    let s = iso?.trim();
    if s.is_empty() {
        return None;
    }
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.timestamp_millis())
}

fn extract_email_from_status(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| c == '(' || c == ')' || c == '.' || c == ',');
        if cleaned.contains('@') && cleaned.contains('.') {
            return Some(cleaned.to_string());
        }
    }
    None
}

fn parse_agy_usage(stdout: &str) -> Result<Value, String> {
    let start = stdout.find('{').ok_or("未在 agy 输出中找到有效 JSON")?;
    let end = stdout.rfind('}').ok_or("未在 agy 输出中找到有效 JSON")?;
    if end <= start {
        return Err("无效 JSON 边界".into());
    }
    let payload: Value = serde_json::from_str(&stdout[start..=end]).map_err(|e| e.to_string())?;
    if payload.get("status").and_then(Value::as_str) != Some("SUCCESS") {
        return Err("agy 返回状态异常".into());
    }

    let mut buckets: HashMap<String, &Value> = HashMap::new();
    if let Some(groups) = payload.pointer("/command/data/groups").and_then(Value::as_array) {
        for g in groups {
            if let Some(bs) = g.get("buckets").and_then(Value::as_array) {
                for b in bs {
                    if let Some(id) = b.get("id").and_then(Value::as_str) {
                        buckets.insert(id.to_string(), b);
                    }
                }
            }
        }
    }

    let extract = |bid: &str| -> (Option<i64>, Option<i64>) {
        if let Some(b) = buckets.get(bid) {
            let pct = b
                .get("remaining_fraction")
                .and_then(Value::as_f64)
                .map(|f| (f.clamp(0.0, 1.0) * 100.0).round() as i64);
            let reset = parse_iso_to_ms(b.get("reset_time").and_then(Value::as_str));
            (pct, reset)
        } else {
            (None, None)
        }
    };

    let (gw_pct, gw_reset) = extract("gemini-weekly");
    let (g5_pct, g5_reset) = extract("gemini-5h");
    let (tpw_pct, tpw_reset) = extract("3p-weekly");
    let (tp5_pct, tp5_reset) = extract("3p-5h");

    // 无 5h 桶且无 3p 桶时确定为 Free；存在付费桶时默认按 Google AI Pro 标注（用户如为 Ultra/Team 可在编辑中手动修改并持久化保留）。
    let inferred_tier: &str = if g5_pct.is_none() && tpw_pct.is_none() && tp5_pct.is_none() {
        "Free"
    } else {
        "Google AI Pro"
    };

    Ok(json!({
        "weeklyPct": gw_pct,
        "weeklyResetAt": gw_reset,
        "fiveHourPct": g5_pct,
        "fiveHourResetAt": g5_reset,
        "thirdPartyWeeklyPct": tpw_pct,
        "thirdPartyWeeklyResetAt": tpw_reset,
        "thirdPartyFiveHourPct": tp5_pct,
        "thirdPartyFiveHourResetAt": tp5_reset,
        "inferredTier": inferred_tier
    }))
}

#[tauri::command]
async fn sync_agy() -> Value {
    let Some(exe) = find_agy_exe() else {
        return json!({
            "ok": false,
            "available": false,
            "error": "未找到官方 agy CLI，请在「设置」查看安装命令。"
        });
    };

    let email = match run_hidden_command(&exe, &["login", "--status"], 8).await {
        Ok((true, out, err)) => extract_email_from_status(&format!("{out}\n{err}")),
        _ => None,
    };

    match run_hidden_command(&exe, &["usage", "--json"], 25).await {
        Ok((true, out, _)) => match parse_agy_usage(&out) {
            Ok(quota) => json!({ "ok": true, "available": true, "email": email, "quota": quota }),
            Err(e) => json!({ "ok": false, "available": true, "email": email, "error": e }),
        },
        Ok((false, out, err)) => {
            let msg = if !err.trim().is_empty() { err.trim().to_string() } else { out.trim().to_string() };
            json!({ "ok": false, "available": true, "email": email, "error": msg })
        }
        Err(e) => json!({ "ok": false, "available": true, "email": email, "error": e }),
    }
}

// ==================== Codex (Identity + Real-time Quota + Stash Switch) ====================

fn decode_jwt_payload(jwt: &str) -> Value {
    let Some(seg) = jwt.split('.').nth(1) else {
        return Value::Null;
    };
    URL_SAFE_NO_PAD
        .decode(seg)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null)
}

fn parse_codex_plan_label(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "plus" => "ChatGPT Plus".into(),
        "pro" => "ChatGPT Pro 200".into(),
        "team" | "business" => "ChatGPT Business".into(),
        "enterprise" => "ChatGPT Enterprise".into(),
        "edu" => "ChatGPT Edu".into(),
        "go" => "ChatGPT Go".into(),
        "free" => "ChatGPT Free".into(),
        "" => "".into(),
        other => other.to_string(),
    }
}

struct CodexIdentity {
    id: String,
    email: String,
    account_id: String,
    access_token: String,
    refresh_token: String,
    tier: String,
}

fn extract_codex_identity(auth: &Value) -> Option<CodexIdentity> {
    let tokens = auth.get("tokens")?.as_object()?;
    let access_token = tokens.get("access_token")?.as_str()?.trim().to_string();
    if access_token.is_empty() {
        return None;
    }
    let refresh_token = tokens
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let id_token = tokens.get("id_token").and_then(Value::as_str).unwrap_or("");
    let claims = decode_jwt_payload(id_token);
    let auth_claims = claims.get("https://api.openai.com/auth");

    let sub = claims.get("sub").and_then(Value::as_str).unwrap_or("").trim();
    let email = claims.get("email").and_then(Value::as_str).unwrap_or("").trim();
    let account_id = tokens
        .get("account_id")
        .and_then(Value::as_str)
        .or_else(|| auth_claims.and_then(|a| a.get("chatgpt_account_id")).and_then(Value::as_str))
        .unwrap_or("")
        .trim()
        .to_string();
    let plan_raw = auth_claims
        .and_then(|a| a.get("chatgpt_plan_type"))
        .and_then(Value::as_str)
        .unwrap_or("");

    let key = if !sub.is_empty() {
        if !account_id.is_empty() { format!("{sub}:{account_id}") } else { sub.to_string() }
    } else if !account_id.is_empty() {
        format!("acc:{account_id}")
    } else if !email.is_empty() {
        format!("email:{email}")
    } else {
        "codex-default".to_string()
    };

    let display_email = if !email.is_empty() {
        email.to_string()
    } else if !account_id.is_empty() {
        account_id.clone()
    } else {
        "OpenAI Codex".to_string()
    };

    Some(CodexIdentity {
        id: key,
        email: display_email,
        account_id,
        access_token,
        refresh_token,
        tier: parse_codex_plan_label(plan_raw),
    })
}

fn load_codex_stash() -> Value {
    let path = codex_stash_file();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if v.get("entries").and_then(Value::as_object).is_some() {
                return v;
            }
        }
    }
    json!({ "version": 1, "entries": {} })
}

fn stash_live_codex_auth() -> Option<CodexIdentity> {
    let text = fs::read_to_string(codex_auth_file()).ok()?;
    let auth: Value = serde_json::from_str(&text).ok()?;
    let ident = extract_codex_identity(&auth)?;
    let mut stash = load_codex_stash();
    if let Some(entries) = stash.get_mut("entries").and_then(Value::as_object_mut) {
        entries.insert(
            ident.id.clone(),
            json!({
                "email": ident.email,
                "accountId": ident.account_id,
                "tier": ident.tier,
                "savedAt": now_ms(),
                "auth": auth
            }),
        );
    }
    let _ = atomic_write_json(&codex_stash_file(), &stash, true);
    Some(ident)
}

fn read_codex_session_fallback() -> Option<Value> {
    let sessions_dir = dirs::home_dir()?.join(".codex").join("sessions");
    if !sessions_dir.exists() {
        return None;
    }
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    fn collect(dir: &Path, out: &mut Vec<(SystemTime, PathBuf)>) {
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    collect(&p, out);
                } else if p.extension().and_then(|s| s.to_str()) == Some("jsonl") {
                    if let Ok(meta) = p.metadata() {
                        if let Ok(mtime) = meta.modified() {
                            out.push((mtime, p));
                        }
                    }
                }
            }
        }
    }
    collect(&sessions_dir, &mut files);
    files.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, path) in files.into_iter().take(6) {
        if let Ok(content) = fs::read_to_string(&path) {
            for line in content.lines().rev() {
                if !line.contains("\"rate_limits\":{") {
                    continue;
                }
                if let Ok(obj) = serde_json::from_str::<Value>(line) {
                    if let Some(rl) = obj.pointer("/payload/rate_limits") {
                        let to_rem = |b: Option<&Value>| -> (i64, Option<i64>) {
                            if let Some(used) = b.and_then(|x| x.get("used_percent")).and_then(Value::as_f64) {
                                let rem = (100.0 - used).clamp(0.0, 100.0).round() as i64;
                                let reset = if used > 0.0 {
                                    b.and_then(|x| x.get("resets_at")).and_then(Value::as_f64).map(|t| (t * 1000.0) as i64)
                                } else {
                                    None
                                };
                                (rem, reset)
                            } else {
                                (100, None)
                            }
                        };
                        let (fp, fr) = to_rem(rl.get("primary"));
                        let (wp, wr) = to_rem(rl.get("secondary"));
                        return Some(json!({
                            "fiveHourPct": fp,
                            "fiveHourResetAt": fr,
                            "weeklyPct": wp,
                            "weeklyResetAt": wr
                        }));
                    }
                }
            }
        }
    }
    None
}

fn parse_codex_credits_balance(credits: &Value) -> Option<f64> {
    if !credits
        .get("has_credits")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return None;
    }
    if credits
        .get("unlimited")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return None;
    }
    let bal = match credits.get("balance") {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }?;
    if bal.is_finite() && bal > 0.0 {
        Some(bal)
    } else {
        None
    }
}

fn parse_codex_reset_credits(body: &Value, now: chrono::DateTime<chrono::Utc>) -> Option<Vec<Value>> {
    let obj = body.as_object()?;
    let mut parsed: Vec<(Option<chrono::DateTime<chrono::Utc>>, Value)> = Vec::new();
    if let Some(list) = obj.get("credits").and_then(Value::as_array) {
        for item in list {
            if item.get("status").and_then(Value::as_str) != Some("available") {
                continue;
            }
            match item.get("expires_at").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                None => parsed.push((None, Value::Null)),
                Some(raw) => match DateTime::parse_from_rfc3339(raw) {
                    Ok(dt) => {
                        let utc = dt.with_timezone(&chrono::Utc);
                        if utc > now {
                            parsed.push((Some(utc), Value::String(utc.to_rfc3339())));
                        }
                    }
                    Err(_) => parsed.push((None, Value::Null)),
                },
            }
        }
    }
    parsed.sort_by(|(a, _), (b, _)| match (a, b) {
        (Some(da), Some(db)) => da.cmp(db),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    Some(parsed.into_iter().map(|(_, v)| v).collect())
}

async fn query_codex_reset_credits(
    client: &reqwest::Client,
    access_token: &str,
    account_id: &str,
) -> Option<Vec<Value>> {
    let mut req = client
        .get("https://chatgpt.com/backend-api/wham/rate-limit-reset-credits")
        .timeout(Duration::from_secs(8))
        .header("Authorization", format!("Bearer {access_token}"))
        .header("User-Agent", "codex-cli")
        .header("Accept", "application/json")
        .header("OpenAI-Beta", "codex-1");
    if !account_id.is_empty() {
        req = req.header("ChatGPT-Account-Id", account_id);
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: Value = resp.json().await.ok()?;
    parse_codex_reset_credits(&body, chrono::Utc::now())
}

async fn query_codex_wham(client: &reqwest::Client, access_token: &str, account_id: &str) -> Result<(Value, Option<String>), (bool, String)> {
    let mut req = client
        .get("https://chatgpt.com/backend-api/wham/usage")
        .header("Authorization", format!("Bearer {access_token}"))
        .header("User-Agent", "codex-cli")
        .header("Accept", "application/json");
    if !account_id.is_empty() {
        req = req.header("ChatGPT-Account-Id", account_id);
    }

    let resp = req.send().await.map_err(|e| (false, e.to_string()))?;
    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        return Err((true, format!("凭据已过期 (HTTP {status})")));
    }
    if !(200..300).contains(&status) {
        return Err((false, format!("HTTP {status}")));
    }

    let body: Value = resp.json().await.map_err(|e| (false, e.to_string()))?;
    let mut fp = 100i64;
    let mut fr: Option<i64> = None;
    let mut wp = 100i64;
    let mut wr: Option<i64> = None;

    if let Some(rl) = body.get("rate_limit") {
        for key in ["primary_window", "secondary_window"] {
            if let Some(w) = rl.get(key).and_then(Value::as_object) {
                if let Some(used) = w.get("used_percent").and_then(Value::as_f64) {
                    let rem = (100.0 - used).clamp(0.0, 100.0).round() as i64;
                    let reset = if used > 0.0 {
                        w.get("reset_at").and_then(Value::as_f64).map(|t| (t * 1000.0) as i64)
                    } else {
                        None
                    };
                    let secs = w.get("limit_window_seconds").and_then(Value::as_i64).unwrap_or(0);
                    if secs <= 86400 {
                        fp = rem;
                        fr = reset;
                    } else {
                        wp = rem;
                        wr = reset;
                    }
                }
            }
        }
    }

    let plan_label = body
        .get("plan_type")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(parse_codex_plan_label);

    let credits_balance = body.get("credits").and_then(parse_codex_credits_balance);

    Ok((
        json!({
            "fiveHourPct": fp,
            "fiveHourResetAt": fr,
            "weeklyPct": wp,
            "weeklyResetAt": wr,
            "creditsBalance": credits_balance
        }),
        plan_label,
    ))
}

async fn refresh_codex_oauth_token(
    client: &reqwest::Client,
    refresh_token: &str,
) -> Result<(String, Option<String>, Option<String>), String> {
    let body = form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "refresh_token")
        .append_pair("refresh_token", refresh_token)
        .append_pair("client_id", CODEX_CLIENT_ID)
        .append_pair("scope", "openid profile email")
        .finish();

    let resp = client
        .post(CODEX_OAUTH_TOKEN_URL)
        .timeout(Duration::from_secs(20))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("User-Agent", format!("quota-board/{APP_VERSION}"))
        .body(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }

    let payload: Value = resp.json().await.map_err(|e| e.to_string())?;
    let access_token = payload
        .get("access_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "响应缺少 access_token".to_string())?
        .to_string();
    let new_refresh = payload
        .get("refresh_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let new_id = payload
        .get("id_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    Ok((access_token, new_refresh, new_id))
}

#[tauri::command]
async fn sync_codex() -> Value {
    let live_ident = stash_live_codex_auth();
    let live_id = live_ident.as_ref().map(|i| i.id.clone());

    let mut stash = load_codex_stash();
    let entries_snapshot: Vec<(String, Value)> = match stash.get("entries").and_then(Value::as_object) {
        Some(map) if !map.is_empty() => map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        _ => {
            return json!({ "ok": false, "accounts": [], "error": "未检测到已登录的 Codex 账号" });
        }
    };

    let mut data = read_accounts_value();
    let mut prev_map: HashMap<String, Value> = HashMap::new();
    if let Some(arr) = data.get("codexAccounts").and_then(Value::as_array) {
        for item in arr {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                prev_map.insert(id.to_string(), item.clone());
            }
        }
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap_or_default();

    let ts = now_ms();
    let mut updated: Vec<Value> = Vec::new();
    let mut stash_dirty = false;

    for (cid, entry) in &entries_snapshot {
        let mut auth = entry.get("auth").cloned().unwrap_or(Value::Null);
        let ident = extract_codex_identity(&auth);
        let prev = prev_map.get(cid);

        let is_active = live_id.as_deref() == Some(cid.as_str());
        let mut tier = prev
            .and_then(|p| p.get("tier"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| ident.as_ref().map(|i| i.tier.clone()))
            .or_else(|| entry.get("tier").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_default();

        let email = ident
            .as_ref()
            .map(|i| i.email.clone())
            .or_else(|| entry.get("email").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| "OpenAI Codex".into());

        let notes = prev
            .and_then(|p| p.get("notes"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        let tier_customized = prev
            .and_then(|p| p.get("tierCustomized"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let mut fp = prev.and_then(|p| p.get("fiveHourPct")).and_then(Value::as_i64).unwrap_or(100);
        let mut fr = prev.and_then(|p| p.get("fiveHourResetAt")).and_then(Value::as_i64);
        let mut wp = prev.and_then(|p| p.get("weeklyPct")).and_then(Value::as_i64).unwrap_or(100);
        let mut wr = prev.and_then(|p| p.get("weeklyResetAt")).and_then(Value::as_i64);
        let mut credits_balance = prev.and_then(|p| p.get("creditsBalance")).and_then(Value::as_f64);
        let mut reset_credits = prev
            .and_then(|p| p.get("resetCreditsExpiresAt"))
            .and_then(Value::as_array)
            .cloned();
        let mut last_rec = prev.and_then(|p| p.get("lastRecordedAt")).and_then(Value::as_i64);
        let mut expired = false;

        if let Some(id_ref) = &ident {
            let (mut result, mut reset_res) = tokio::join!(
                query_codex_wham(&client, &id_ref.access_token, &id_ref.account_id),
                query_codex_reset_credits(&client, &id_ref.access_token, &id_ref.account_id),
            );

            // Access token expired -> try silent refresh_token renewal before marking expired
            if matches!(result, Err((true, _))) && !id_ref.refresh_token.is_empty() {
                if let Ok((new_access, new_refresh, new_id)) =
                    refresh_codex_oauth_token(&client, &id_ref.refresh_token).await
                {
                    if let Some(tok_obj) = auth.get_mut("tokens").and_then(Value::as_object_mut) {
                        tok_obj.insert("access_token".into(), Value::String(new_access.clone()));
                        if let Some(rt) = new_refresh {
                            tok_obj.insert("refresh_token".into(), Value::String(rt));
                        }
                        if let Some(it) = new_id {
                            tok_obj.insert("id_token".into(), Value::String(it));
                        }
                    }
                    if let Some(auth_obj) = auth.as_object_mut() {
                        auth_obj.insert("last_refresh".into(), Value::String(chrono::Utc::now().to_rfc3339()));
                    }
                    if let Some(entries_map) = stash.get_mut("entries").and_then(Value::as_object_mut) {
                        if let Some(item_obj) = entries_map.get_mut(cid).and_then(Value::as_object_mut) {
                            item_obj.insert("auth".into(), auth.clone());
                            item_obj.insert("savedAt".into(), json!(now_ms()));
                            stash_dirty = true;
                        }
                    }
                    if is_active {
                        let _ = atomic_write_json(&codex_auth_file(), &auth, true);
                    }
                    let (r2, rc2) = tokio::join!(
                        query_codex_wham(&client, &new_access, &id_ref.account_id),
                        query_codex_reset_credits(&client, &new_access, &id_ref.account_id),
                    );
                    result = r2;
                    reset_res = rc2;
                }
            }

            match result {
                Ok((q, plan_label)) => {
                    fp = q["fiveHourPct"].as_i64().unwrap_or(100);
                    fr = q["fiveHourResetAt"].as_i64();
                    wp = q["weeklyPct"].as_i64().unwrap_or(100);
                    wr = q["weeklyResetAt"].as_i64();
                    credits_balance = q.get("creditsBalance").and_then(Value::as_f64);
                    if let Some(rc) = reset_res {
                        reset_credits = Some(rc);
                    }
                    last_rec = Some(ts);
                    if let Some(pl) = plan_label {
                        if !tier_customized {
                            tier = pl;
                        }
                    }
                }
                Err((is_exp, _)) => {
                    if is_exp {
                        expired = true;
                    } else if is_active {
                        if let Some(fb) = read_codex_session_fallback() {
                            fp = fb["fiveHourPct"].as_i64().unwrap_or(100);
                            fr = fb["fiveHourResetAt"].as_i64();
                            wp = fb["weeklyPct"].as_i64().unwrap_or(100);
                            wr = fb["weeklyResetAt"].as_i64();
                            last_rec = Some(ts);
                        }
                    }
                }
            }
        }

        updated.push(json!({
            "id": cid,
            "email": email,
            "tier": tier,
            "tierCustomized": tier_customized,
            "notes": notes,
            "active": is_active,
            "fiveHourPct": fp,
            "fiveHourResetAt": fr,
            "weeklyPct": wp,
            "weeklyResetAt": wr,
            "creditsBalance": credits_balance,
            "resetCreditsExpiresAt": reset_credits,
            "lastRecordedAt": last_rec,
            "expired": expired
        }));
    }

    if stash_dirty {
        let _ = atomic_write_json(&codex_stash_file(), &stash, true);
    }

    updated.sort_by(|a, b| {
        let aa = a.get("active").and_then(Value::as_bool).unwrap_or(false);
        let ba = b.get("active").and_then(Value::as_bool).unwrap_or(false);
        ba.cmp(&aa)
    });

    data["codexAccounts"] = Value::Array(updated.clone());
    let _ = save_accounts_value(data);
    json!({ "ok": true, "liveId": live_id, "accounts": updated })
}

async fn write_oauth_http_response(stream: &mut tokio::net::TcpStream, status: &str, html_body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html_body}",
        html_body.as_bytes().len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn oauth_result_page(title: &str, detail: &str) -> String {
    format!(
        "<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"UTF-8\"><title>{title} · Quota Board</title><style>body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#edf3f6;color:#182a33;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI','Microsoft YaHei',sans-serif;}}.box{{background:#fbfcfd;border:1px solid #c7d8df;border-radius:16px;padding:28px 32px;max-width:420px;text-align:center;}}h1{{margin:0 0 10px;font-size:18px;font-weight:600;}}p{{margin:0;font-size:14px;color:#586a73;line-height:1.6;}}</style></head><body><div class=\"box\"><h1>{title}</h1><p>{detail}</p></div></body></html>"
    )
}

#[tauri::command]
async fn cancel_codex_oauth() {
    if let Some(tx) = codex_oauth_cancel_slot().lock().await.take() {
        let _ = tx.send(());
    }
}

#[tauri::command]
async fn add_codex_account(app: tauri::AppHandle) -> Value {
    // Cancel any existing login flow we started before binding port 1455
    if let Some(prev_tx) = codex_oauth_cancel_slot().lock().await.take() {
        let _ = prev_tx.send(());
        tokio::time::sleep(Duration::from_millis(120)).await;
    }

    let listener = match tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 1455)).await {
        Ok(l) => l,
        Err(_) => {
            return json!({
                "ok": false,
                "error": "本地回调端口 1455 正被占用，请先关闭其他登录窗口后重试"
            });
        }
    };

    let verifier = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let state_token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));

    let mut url = match Url::parse("https://auth.openai.com/oauth/authorize") {
        Ok(u) => u,
        Err(e) => return json!({ "ok": false, "error": e.to_string() }),
    };
    url.query_pairs_mut().extend_pairs([
        ("response_type", "code"),
        ("client_id", CODEX_CLIENT_ID),
        ("redirect_uri", CODEX_OAUTH_REDIRECT_URI),
        ("scope", "openid profile email offline_access api.connectors.read api.connectors.invoke"),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
        ("state", state_token.as_str()),
        ("id_token_add_organizations", "true"),
        ("codex_cli_simplified_flow", "true"),
        ("originator", "codex_cli_rs"),
    ]);
    let auth_url = url.to_string();

    let (cancel_tx, mut cancel_rx) = tokio::sync::oneshot::channel::<()>();
    {
        *codex_oauth_cancel_slot().lock().await = Some(cancel_tx);
    }

    let _ = app.emit(
        "codex-oauth-status",
        json!({ "stage": "waiting", "authUrl": auth_url }),
    );
    let _ = open::that(&auth_url);

    let deadline = tokio::time::Instant::now() + Duration::from_secs(300);
    let mut auth_code: Option<String> = None;
    let mut flow_err: Option<String> = None;
    let mut cancelled = false;

    loop {
        let remain = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remain.is_zero() {
            flow_err = Some("等待浏览器登录超时，请重试".into());
            break;
        }
        tokio::select! {
            _ = &mut cancel_rx => {
                cancelled = true;
                break;
            }
            accept_res = tokio::time::timeout(remain, listener.accept()) => {
                let Ok(Ok((mut stream, _))) = accept_res else {
                    flow_err = Some("等待浏览器登录超时，请重试".into());
                    break;
                };
                let mut buf = [0u8; 8192];
                let n = match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await {
                    Ok(Ok(n)) if n > 0 => n,
                    _ => continue,
                };
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");
                let target = first_line.split_whitespace().nth(1).unwrap_or("");
                let (path, query) = target.split_once('?').unwrap_or((target, ""));
                if path != "/auth/callback" {
                    write_oauth_http_response(&mut stream, "404 Not Found", "Not Found").await;
                    continue;
                }

                let mut params: HashMap<String, String> = HashMap::new();
                for (k, v) in form_urlencoded::parse(query.as_bytes()) {
                    params.insert(k.into_owned(), v.into_owned());
                }

                if params.get("state").map(String::as_str) != Some(state_token.as_str()) {
                    let body = oauth_result_page("回调校验失败", "请返回 Quota Board 重新发起添加账号。");
                    write_oauth_http_response(&mut stream, "400 Bad Request", &body).await;
                    continue;
                }

                if let Some(code) = params.get("code").filter(|s| !s.is_empty()) {
                    let body = oauth_result_page("授权成功", "已收到 OpenAI 登录授权，请返回 Quota Board 查看（此标签页可关闭）。");
                    write_oauth_http_response(&mut stream, "200 OK", &body).await;
                    auth_code = Some(code.clone());
                    break;
                } else {
                    let body = oauth_result_page("授权已取消", "未完成登录授权，可返回 Quota Board 重试。");
                    write_oauth_http_response(&mut stream, "200 OK", &body).await;
                    flow_err = Some("浏览器授权已取消或被拒绝".into());
                    break;
                }
            }
        }
    }

    drop(listener);
    let _ = codex_oauth_cancel_slot().lock().await.take();

    if cancelled {
        return json!({ "ok": false, "cancelled": true });
    }
    let Some(code) = auth_code else {
        return json!({ "ok": false, "error": flow_err.unwrap_or_else(|| "登录未完成".into()) });
    };

    let _ = app.emit("codex-oauth-status", json!({ "stage": "exchanging" }));

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .build()
        .unwrap_or_default();

    let form_body = form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("code", &code)
        .append_pair("redirect_uri", CODEX_OAUTH_REDIRECT_URI)
        .append_pair("client_id", CODEX_CLIENT_ID)
        .append_pair("code_verifier", &verifier)
        .finish();

    let token_resp = match client
        .post(CODEX_OAUTH_TOKEN_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("User-Agent", format!("quota-board/{APP_VERSION}"))
        .body(form_body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => return json!({ "ok": false, "error": format!("换取登录凭据失败：{e}") }),
    };

    if !token_resp.status().is_success() {
        return json!({
            "ok": false,
            "error": format!("换取登录凭据失败（HTTP {}），请重试", token_resp.status().as_u16())
        });
    }

    let token_json: Value = match token_resp.json().await {
        Ok(v) => v,
        Err(e) => return json!({ "ok": false, "error": format!("解析登录凭据失败：{e}") }),
    };

    let access_token = token_json.get("access_token").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let refresh_token = token_json.get("refresh_token").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let id_token = token_json.get("id_token").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if access_token.is_empty() {
        return json!({ "ok": false, "error": "登录返回缺少访问凭据" });
    }

    let claims = decode_jwt_payload(&id_token);
    let account_id = claims
        .get("https://api.openai.com/auth")
        .and_then(|a| a.get("chatgpt_account_id"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();

    let auth_val = json!({
        "auth_mode": "chatgpt",
        "OPENAI_API_KEY": Value::Null,
        "tokens": {
            "id_token": id_token,
            "access_token": access_token,
            "refresh_token": refresh_token,
            "account_id": account_id
        },
        "last_refresh": chrono::Utc::now().to_rfc3339()
    });

    let Some(ident) = extract_codex_identity(&auth_val) else {
        return json!({ "ok": false, "error": "无法识别新登录的 Codex 账号身份" });
    };

    // Preserve currently active ~/.codex/auth.json in stash first, without touching it
    let _ = stash_live_codex_auth();
    let mut stash = load_codex_stash();
    if let Some(entries) = stash.get_mut("entries").and_then(Value::as_object_mut) {
        entries.insert(
            ident.id.clone(),
            json!({
                "email": ident.email,
                "accountId": ident.account_id,
                "tier": ident.tier,
                "savedAt": now_ms(),
                "auth": auth_val
            }),
        );
    }
    if let Err(e) = atomic_write_json(&codex_stash_file(), &stash, true) {
        return json!({ "ok": false, "error": format!("保存凭据失败：{e}") });
    }

    let _ = app.emit(
        "codex-oauth-status",
        json!({ "stage": "syncing", "email": ident.email }),
    );
    let sync_res = sync_codex().await;
    json!({
        "ok": true,
        "email": ident.email,
        "accounts": sync_res["accounts"]
    })
}

#[tauri::command]
fn switch_codex(id: String) -> Value {
    stash_live_codex_auth();
    let stash = load_codex_stash();
    let Some(entry) = stash.pointer(&format!("/entries/{}", id.replace('~', "~0").replace('/', "~1"))) else {
        return json!({ "ok": false, "error": "本地暂存中未找到该 Codex 账号凭据，请重新登录后同步。" });
    };
    let Some(auth) = entry.get("auth") else {
        return json!({ "ok": false, "error": "暂存凭据无效" });
    };
    if let Err(e) = atomic_write_json(&codex_auth_file(), auth, true) {
        return json!({ "ok": false, "error": format!("写入 auth.json 失败: {e}") });
    }

    let mut data = read_accounts_value();
    if let Some(arr) = data.get_mut("codexAccounts").and_then(Value::as_array_mut) {
        for acc in arr.iter_mut() {
            let matched = acc.get("id").and_then(Value::as_str) == Some(id.as_str());
            acc["active"] = json!(matched);
        }
    }
    let _ = save_accounts_value(data);
    let email = entry.get("email").and_then(Value::as_str).unwrap_or("");
    json!({ "ok": true, "activeId": id, "email": email })
}

#[tauri::command]
fn delete_codex(id: String) -> Value {
    let mut stash = load_codex_stash();
    if let Some(entries) = stash.get_mut("entries").and_then(Value::as_object_mut) {
        if entries.remove(&id).is_some() {
            let _ = atomic_write_json(&codex_stash_file(), &stash, true);
        }
    }
    let mut data = read_accounts_value();
    if let Some(arr) = data.get_mut("codexAccounts").and_then(Value::as_array_mut) {
        arr.retain(|a| a.get("id").and_then(Value::as_str) != Some(id.as_str()));
    }
    let _ = save_accounts_value(data);
    json!({ "ok": true })
}

// ==================== App Info, Update Check & External Links ====================

#[tauri::command]
fn load_accounts() -> Value {
    read_accounts_value()
}

#[tauri::command]
fn save_accounts(payload: Value) -> Result<Value, String> {
    save_accounts_value(payload)
}

#[tauri::command]
fn get_app_info() -> Value {
    json!({
        "version": APP_VERSION,
        "repo": GITHUB_REPO,
        "repoUrl": format!("https://github.com/{GITHUB_REPO}"),
        "releasesUrl": format!("https://github.com/{GITHUB_REPO}/releases"),
        "changelog": [
            {
                "version": "0.3.18",
                "date": "2026-12-20",
                "items": [
                    "重构编辑账号弹窗的删除二次确认：改为单底栏原地切换（0px 高度跳动），消除双底栏重复取消/删除按钮，并补齐亮暗主题实心危险按钮对比度与防重复提交锁"
                ]
            },
            {
                "version": "0.3.17",
                "date": "2026-12-20",
                "items": [
                    "Codex 账号卡片底栏新增「限额重置次数」与「额外点数余额」展示（仅在有余额或可用次数时显示，为 0 自动隐藏）",
                    "鼠标悬浮在重置次数上即可查看每次可用次数的具体到期时间，过期后实时自动剔除计数"
                ]
            },
            {
                "version": "0.3.16",
                "date": "2026-12-20",
                "items": [
                    "接入 mrcap-ui / OpenMigo 同款主题切换「宣纸墨韵羽化扩散 + 边缘主题色柔光」View Transitions 动效（尊重系统减少动态效果设置）"
                ]
            },
            {
                "version": "0.3.15",
                "date": "2026-12-20",
                "items": [
                    "修复切换曜石 / 绛紫深色主题时系统顶部标题栏仍保持浅白色的问题，原生窗口标题栏现随主题自动同步深/浅外观"
                ]
            },
            {
                "version": "0.3.14",
                "date": "2026-12-20",
                "items": [
                    "Antigravity 同步检测到付费额度（含 5 小时与 Claude/GPT 桶）时默认自动标注为 Pro，从 Free 升级或未标注账号同步后自动补齐；手动改过 Ultra/Team 等档位仍永久保留"
                ]
            },
            {
                "version": "0.3.13",
                "date": "2026-12-20",
                "items": [
                    "按 mrcap-ui 规范重构「设置」弹窗：精简宽幅、外观改用单行分段控件、下划线双页签、安装说明默认折叠并移除无用的通知开关",
                    "修复 Antigravity 账号从 Free 升级为付费订阅后仍滞留「Free」标签的问题（支持 Free 与付费状态双向自动同步）"
                ]
            },
            {
                "version": "0.3.12",
                "date": "2026-12-19",
                "items": [
                    "Codex 页签新增「添加账号」：直接在浏览器完成 OpenAI 登录授权并收录，不退出正在使用的 Codex 客户端，老号凭据不会失效",
                    "新增 Codex 暂存账号自动续期（refresh_token）：老号长期放置导致访问令牌到期时自动静默刷新，减少凭据过期"
                ]
            },
            {
                "version": "0.3.11",
                "date": "2026-12-19",
                "items": [
                    "修复账号凭据过期后倒计时停止、且 0% / 53% 错误显示「当前满血」的问题：凭据过期状态下依然按已记录重置时间继续实时倒计时并在到点自动恢复满血",
                    "修正缺少重置时间戳但额度不足 100% 时的文案显示，不再误报「当前满血」"
                ]
            },
            {
                "version": "0.3.10",
                "date": "2026-12-19",
                "items": [
                    "倒计时改为直观中文「小时 / 分 / 秒」与「天 / 时 / 分 / 秒」格式，数字提至 14px 深色加粗、单位 11px 轻灰，主次更清晰",
                    "侧栏「当前使用」图标更换为极简仪表盘（Gauge），与全局 Lucide 线框风格统一",
                    "20%–49% 健康分档更名为「可用」（充足 → 可用 → 即将耗尽 → 冷却中），消除误解与焦虑"
                ]
            },
            {
                "version": "0.3.9",
                "date": "2026-12-19",
                "items": [
                    "修复切换筛选标签时因纵向滚动条出现/消失导致右侧整体水平偏移 5px 的抖动问题（将滚动条槽位固定到根元素 html，并锁定筛选标签粗体宽度，实现 0.00px 零位移切换）"
                ]
            },
            {
                "version": "0.3.8",
                "date": "2026-12-19",
                "items": [
                    "接入官方 tauri-plugin-updater 签名自动更新：弹窗内直接点「立即更新」，实时显示下载进度、校验数字签名并静默安装重启",
                    "网络异常或下载失败时自动保留「手动前往 GitHub 下载」兜底入口"
                ]
            },
            {
                "version": "0.3.7",
                "date": "2026-12-19",
                "items": [
                    "理顺信息层级：左栏精简为纯范围导航（宽度收紧至 196px），健康分档移至右侧内容区顶部作为内联筛选条，统计数字严格跟随当前视图",
                    "「全部 / Antigravity / Codex」统一按健康分档分组与筛选；单分档视图与「当前使用」自动隐藏筛选条，选中单档时隐藏重复分组标题",
                    "清理卡片空底栏占位符「—」，并完善倒计时归零后当前筛选分档为空时的兜底恢复入口"
                ]
            },
            {
                "version": "0.3.6",
                "date": "2026-12-19",
                "items": [
                    "全新单左侧栏导航布局：集中承接「当前使用 / 全部 / Antigravity / Codex」视图切换与账号计数，「设置」沉至侧栏底部",
                    "新增侧栏「额度分档」实时目录：任意视图下直览全池各分档数量，点击一键跳转至「全部」对应分组并平滑定位",
                    "补齐四套主题侧栏语义配色，右侧吸顶顶栏聚焦唯一视图标题与主操作「同步」，窄屏（<860px）自动折叠回顶部导航",
                    "桌面端默认窗口宽度调整为 1000×700，并按右侧内容可用宽度重新校准双列 / 三列断点"
                ]
            },
            {
                "version": "0.3.5",
                "date": "2026-12-19",
                "items": [
                    "「全部」页签细化健康分档：充足（≥50%）/ 余量偏低（20%–49%）/ 即将耗尽（<20%）/ 冷却中·耗尽 / 异常·未同步，与进度条颜色严格一致",
                    "同分账号优先将最快刷新的账号排在前面"
                ]
            },
            {
                "version": "0.3.4",
                "date": "2026-12-19",
                "items": [
                    "顶栏 Tab 与操作区支持吸顶冻结（滚动时自动启用半透明毛玻璃与轻分割底线）"
                ]
            },
            {
                "version": "0.3.3",
                "date": "2026-12-19",
                "items": [
                    "新增「全部」页签：跨 Antigravity 与 Codex 统一按「可用 / 冷却中·耗尽 / 异常·未同步」分组展示",
                    "升级木桶瓶颈排序算法：综合 5 小时与每周额度打分，周额度耗尽或偏低不再被误判为满血；冷却组按最快恢复时间排序",
                    "宽屏与全屏自动切换 2 列 / 3 列布局，一屏总览更多账号"
                ]
            },
            {
                "version": "0.3.2",
                "date": "2026-12-19",
                "items": [
                    "修复 Antigravity 免费账号误显示为 Pro 的问题：自动识别 Free 档位，无法确定付费细分档位时不再瞎猜写死",
                    "无 5 小时额度或无 Claude/GPT 分组的账号不再伪造 100%，诚实显示为无此项"
                ]
            },
            {
                "version": "0.3.1",
                "date": "2026-12-19",
                "items": [
                    "修复 Tauri 桌面端开启满血恢复通知提示「未授予浏览器通知权限」的问题，改用原生系统通知",
                    "隔离 Windows 后台 agy.exe 子进程环境并禁用自动更新，修复点击同步时偶发黑框闪烁"
                ]
            },
            {
                "version": "0.3.0",
                "date": "2026-12-19",
                "items": [
                    "全新升级为 Tauri 2 原生桌面客户端，零 Python 依赖，安装包更小",
                    "新增系统托盘常驻：关闭窗口自动最小化到托盘，单击托盘图标随时唤起",
                    "完整迁移 Antigravity 只读同步与 Codex 实时查额/一键切号至原生 Rust 后端"
                ]
            },
            {
                "version": "0.2.0",
                "date": "2026-12-19",
                "items": [
                    "新增自动检测更新与新版本提示模态框，支持忽略指定版本",
                    "设置弹窗升级为「常规 / 关于」双页签，展示版本号与完整更新日志",
                    "新增顶部 2px 极细同步进度条与满血恢复桌面通知"
                ]
            },
            {
                "version": "0.1.0",
                "date": "2026-12-19",
                "items": [
                    "首个开源版本，支持「当前使用 / Antigravity / Codex」三页签聚焦视图",
                    "内置瓷青 / 曜石 / 松烟 / 绛紫四套语义主题"
                ]
            }
        ]
    })
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let nums: Vec<u32> = v
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .split('.')
        .map(|s| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
        .collect();
    (
        *nums.first().unwrap_or(&0),
        *nums.get(1).unwrap_or(&0),
        *nums.get(2).unwrap_or(&0),
    )
}

#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Value {
    // Prefer signed Tauri updater manifest (latest.json) so desktop users get one-click in-app updates
    if let Ok(updater) = app.updater() {
        if let Ok(maybe_update) = updater.check().await {
            if let Some(update) = maybe_update {
                let latest_ver = update
                    .version
                    .trim()
                    .trim_start_matches(['v', 'V'])
                    .to_string();
                let tag = format!("v{latest_ver}");
                let release_url = format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}");
                return json!({
                    "ok": true,
                    "canAutoUpdate": true,
                    "currentVersion": APP_VERSION,
                    "latestVersion": latest_ver,
                    "tagName": tag,
                    "hasUpdate": true,
                    "releaseUrl": release_url,
                    "downloadUrl": release_url,
                    "releaseNotes": update.body.unwrap_or_default().trim().to_string()
                });
            } else {
                return json!({
                    "ok": true,
                    "canAutoUpdate": true,
                    "currentVersion": APP_VERSION,
                    "latestVersion": APP_VERSION,
                    "tagName": format!("v{APP_VERSION}"),
                    "hasUpdate": false,
                    "releaseUrl": format!("https://github.com/{GITHUB_REPO}/releases"),
                    "downloadUrl": format!("https://github.com/{GITHUB_REPO}/releases"),
                    "releaseNotes": ""
                });
            }
        }
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent(format!("quota-board/{APP_VERSION}"))
        .build()
        .unwrap_or_default();

    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    if let Ok(resp) = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(data) = resp.json::<Value>().await {
                let tag = data.get("tag_name").and_then(Value::as_str).unwrap_or("").trim();
                let latest_ver = tag.trim_start_matches(['v', 'V']);
                let has_update = parse_semver(latest_ver) > parse_semver(APP_VERSION);
                let release_url = data
                    .get("html_url")
                    .and_then(Value::as_str)
                    .unwrap_or(&format!("https://github.com/{GITHUB_REPO}/releases"))
                    .to_string();

                return json!({
                    "ok": true,
                    "canAutoUpdate": false,
                    "currentVersion": APP_VERSION,
                    "latestVersion": latest_ver,
                    "tagName": tag,
                    "hasUpdate": has_update,
                    "releaseUrl": release_url,
                    "downloadUrl": release_url,
                    "releaseNotes": data.get("body").and_then(Value::as_str).unwrap_or("").trim()
                });
            }
        }
    }

    // Fallback: follow github.com/releases/latest redirect (no API rate limit)
    let web_url = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    match client.head(&web_url).send().await {
        Ok(resp) => {
            let final_url = resp.url().as_str().to_string();
            if let Some(pos) = final_url.find("/releases/tag/") {
                let tag = final_url[pos + 14..].split(['?', '#']).next().unwrap_or("").trim();
                let latest_ver = tag.trim_start_matches(['v', 'V']);
                let has_update = parse_semver(latest_ver) > parse_semver(APP_VERSION);
                return json!({
                    "ok": true,
                    "canAutoUpdate": false,
                    "currentVersion": APP_VERSION,
                    "latestVersion": latest_ver,
                    "tagName": tag,
                    "hasUpdate": has_update,
                    "releaseUrl": final_url,
                    "downloadUrl": final_url,
                    "releaseNotes": ""
                });
            }
            json!({ "ok": false, "canAutoUpdate": false, "currentVersion": APP_VERSION, "hasUpdate": false, "error": "无法解析最新版本" })
        }
        Err(e) => json!({ "ok": false, "canAutoUpdate": false, "currentVersion": APP_VERSION, "hasUpdate": false, "error": e.to_string() }),
    }
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("当前已是最新版本".into());
    };

    let mut downloaded: u64 = 0;
    let mut last_emit = std::time::Instant::now()
        .checked_sub(Duration::from_millis(200))
        .unwrap_or_else(std::time::Instant::now);
    let app_dl = app.clone();
    let app_done = app.clone();

    update
        .download_and_install(
            move |chunk_length, content_length| {
                downloaded = downloaded.saturating_add(chunk_length as u64);
                let reached_end = content_length.map(|t| downloaded >= t).unwrap_or(false);
                if reached_end || last_emit.elapsed() >= Duration::from_millis(80) {
                    last_emit = std::time::Instant::now();
                    let _ = app_dl.emit(
                        "update-progress",
                        json!({
                            "stage": "downloading",
                            "downloaded": downloaded,
                            "total": content_length,
                        }),
                    );
                }
            },
            move || {
                let _ = app_done.emit(
                    "update-progress",
                    json!({
                        "stage": "installing",
                    }),
                );
            },
        )
        .await
        .map_err(|e| e.to_string())?;

    app.restart();
}

#[tauri::command]
fn set_window_theme(window: WebviewWindow, dark: bool) -> Result<(), String> {
    let theme = if dark { Theme::Dark } else { Theme::Light };
    window.set_theme(Some(theme)).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_external(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("仅允许打开 HTTP/HTTPS 链接".into());
    }
    open::that(url).map_err(|e| e.to_string())
}

fn main() {
    let _ = Map::new(); // keep import clean if needed
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let show_i = MenuItem::with_id(app, "show", "打开 Quota Board", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Quota Board")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(w) = tray.app_handle().get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_accounts,
            save_accounts,
            sync_agy,
            sync_codex,
            add_codex_account,
            cancel_codex_oauth,
            switch_codex,
            delete_codex,
            get_app_info,
            check_update,
            install_update,
            set_window_theme,
            open_external
        ])
        .run(tauri::generate_context!())
        .expect("error while running Quota Board");
}
