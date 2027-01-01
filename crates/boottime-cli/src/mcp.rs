use std::io::{BufRead, Write};

use boottime_app::{BootTimeHost, SyncPolicy};
use boottime_core::privacy::{redact_command_args, sanitize_path, PrivacyContext};
use boottime_core::{
    AclStatus, AttributionPart, BootComparison, StartupAttribution, StartupInventoryDiff,
    StartupItem,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::CliError;
use crate::{filter_startup_inventory, AppContext, BootDetail, BootOverview};

pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// Exact list of the 7 strictly read-only MCP tools advertised by `boottime --mcp`.
pub use boottime_app::MCP_READ_ONLY_TOOLS as READ_ONLY_TOOLS;

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: Option<String>,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i64,
    message: String,
}

impl JsonRpcResponse {
    fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    fn err(id: Value, code: i64, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
            }),
        }
    }
}

/// Runs the line-delimited JSON-RPC 2.0 MCP server over generic buffered I/O streams.
///
/// Writes strictly JSON-RPC messages to `writer` with zero banners or extra stdout noise.
pub fn run_mcp_server<H: BootTimeHost, R: BufRead, W: Write>(
    reader: R,
    writer: &mut W,
    ctx: &AppContext<'_, H>,
) -> Result<(), CliError> {
    for line_res in reader.lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                write_response(
                    writer,
                    &JsonRpcResponse::err(Value::Null, -32700, format!("Parse error: {e}")),
                )?;
                continue;
            }
        };

        if req.jsonrpc.as_deref() != Some("2.0") {
            let id = req.id.unwrap_or(Value::Null);
            write_response(
                writer,
                &JsonRpcResponse::err(id, -32600, "Invalid Request: jsonrpc must be \"2.0\""),
            )?;
            continue;
        }

        let Some(method) = req.method.as_deref() else {
            let id = req.id.unwrap_or(Value::Null);
            write_response(
                writer,
                &JsonRpcResponse::err(id, -32600, "Invalid Request: missing method"),
            )?;
            continue;
        };

        // Notifications omit `id` and must not receive a response.
        let Some(id) = req.id else {
            continue;
        };

        let response = match method {
            "initialize" => JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "boottime",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ),
            "ping" => JsonRpcResponse::ok(id, json!({})),
            "tools/list" => JsonRpcResponse::ok(id, json!({ "tools": tool_definitions() })),
            "tools/call" => handle_tool_call(id, &req.params, ctx),
            other => JsonRpcResponse::err(id, -32601, format!("Method not found: {other}")),
        };

        write_response(writer, &response)?;
    }

    Ok(())
}

fn write_response<W: Write>(writer: &mut W, resp: &JsonRpcResponse) -> Result<(), CliError> {
    let encoded = serde_json::to_string(resp)?;
    writer.write_all(encoded.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "get_boot_overview",
            "description": "Get current boot info, firmware time, latest boot summary, history coverage, and Event Log read-ACL status.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "list_boots",
            "description": "List recent boot records with boot_type, phase timings, degradation flag & supplementary Windows rolling-baseline degradation details, and startup app counts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 1000,
                        "default": 10,
                        "description": "Maximum number of recent boot records to return."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "get_boot_detail",
            "description": "Get full Boot Phase waterfall, Slowdown Items, and privacy-sanitized Shell-Core startup launch attribution for a boot.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "boot_id": {
                        "type": "string",
                        "description": "Optional Boot Record ID. Defaults to the latest recorded boot."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "compare_boots",
            "description": "Compare Boot Phase deltas and Startup Item diffs between two boots or around a Change Baseline.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "before_boot_id": {
                        "type": "string",
                        "description": "Boot ID for the before side (pair with after_boot_id)."
                    },
                    "after_boot_id": {
                        "type": "string",
                        "description": "Boot ID for the after side (pair with before_boot_id)."
                    },
                    "baseline_id": {
                        "type": "string",
                        "description": "Change Baseline ID to split boots into before/after windows."
                    },
                    "window": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 100,
                        "description": "Optional max boots per side when comparing around baseline_id."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "get_slowdown_ranking",
            "description": "Rank recurring Slowdown Items across recent boots by average delay/duration and linked startup items.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit_boots": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 1000,
                        "default": 10,
                        "description": "Number of recent boots to sample."
                    },
                    "top": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 200,
                        "default": 15,
                        "description": "Maximum number of ranking entries to return."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "list_startup_items",
            "description": "List configured Startup Items with tier (default vs advanced), state, capability, and privacy-sanitized paths.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "include_advanced": {
                        "type": "boolean",
                        "default": false,
                        "description": "Include advanced/system startup sources."
                    },
                    "source_kind": {
                        "type": "string",
                        "description": "Optional StartupSourceKind filter."
                    },
                    "state": {
                        "type": "string",
                        "description": "Optional StartupState filter (enabled, disabled, unknown)."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "list_change_history",
            "description": "List recorded Change Baselines created when startup items were toggled in the GUI or CLI.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 1000,
                        "default": 20,
                        "description": "Maximum number of Change Baselines to return."
                    }
                },
                "additionalProperties": false
            }
        }
    ])
}

fn handle_tool_call<H: BootTimeHost>(
    id: Value,
    params: &Value,
    ctx: &AppContext<'_, H>,
) -> JsonRpcResponse {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return JsonRpcResponse::err(id, -32602, "Invalid params: missing tool name");
    };
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    if !READ_ONLY_TOOLS.contains(&name) {
        return mcp_tool_error(
            id,
            format!("Tool `{name}` is unknown or disallowed (BootTime MCP is strictly read-only)."),
        );
    }

    let result = match name {
        "get_boot_overview" => call_get_boot_overview(ctx),
        "list_boots" => call_list_boots(&args, ctx),
        "get_boot_detail" => call_get_boot_detail(&args, ctx),
        "compare_boots" => call_compare_boots(&args, ctx),
        "get_slowdown_ranking" => call_get_slowdown_ranking(&args, ctx),
        "list_startup_items" => call_list_startup_items(&args, ctx),
        "list_change_history" => call_list_change_history(&args, ctx),
        _ => unreachable!(),
    };

    match result {
        Ok(value) => mcp_tool_ok(id, value),
        Err(err) => mcp_tool_error(id, err.to_string()),
    }
}

fn mcp_tool_ok(id: Value, payload: Value) -> JsonRpcResponse {
    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
    JsonRpcResponse::ok(
        id,
        json!({
            "content": [{ "type": "text", "text": text }],
            "structuredContent": payload,
            "isError": false
        }),
    )
}

fn mcp_tool_error(id: Value, message: String) -> JsonRpcResponse {
    JsonRpcResponse::ok(
        id,
        json!({
            "content": [{ "type": "text", "text": message }],
            "isError": true
        }),
    )
}

fn call_get_boot_overview<H: BootTimeHost>(ctx: &AppContext<'_, H>) -> Result<Value, CliError> {
    let mut overview: BootOverview = ctx.app.get_boot_overview()?.into();
    if let Some(acl) = overview.acl_status.as_mut() {
        sanitize_acl_status(acl, &ctx.privacy);
    }
    if let Some(err) = overview.boot_read_error.as_mut() {
        *err = sanitize_text(err, &ctx.privacy);
    }
    Ok(serde_json::to_value(overview)?)
}

fn call_list_boots<H: BootTimeHost>(
    args: &Value,
    ctx: &AppContext<'_, H>,
) -> Result<Value, CliError> {
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(10)
        .clamp(1, 1000) as usize;
    let (sync_report, boots) = ctx.app.list_boots_with_sync(Some(limit))?;
    Ok(json!({
        "boot_read_status": sync_report.boot_read_status,
        "boots": boots,
    }))
}

fn call_get_boot_detail<H: BootTimeHost>(
    args: &Value,
    ctx: &AppContext<'_, H>,
) -> Result<Value, CliError> {
    let boot_id = args.get("boot_id").and_then(Value::as_str);
    let mut detail: BootDetail = ctx
        .app
        .get_boot_detail(boot_id, SyncPolicy::SyncBeforeRead)?
        .into();
    for s in &mut detail.slowdowns {
        s.name = sanitize_path(&s.name, &ctx.privacy);
        s.display_name = sanitize_text(&s.display_name, &ctx.privacy);
        if let Some(f) = s.friendly_name.as_mut() {
            *f = sanitize_text(f, &ctx.privacy);
        }
    }
    if let Some(attr) = detail.attribution.as_mut() {
        sanitize_attribution(attr, &ctx.privacy);
    }
    Ok(serde_json::to_value(detail)?)
}

fn call_compare_boots<H: BootTimeHost>(
    args: &Value,
    ctx: &AppContext<'_, H>,
) -> Result<Value, CliError> {
    let before = args.get("before_boot_id").and_then(Value::as_str);
    let after = args.get("after_boot_id").and_then(Value::as_str);
    let baseline = args.get("baseline_id").and_then(Value::as_str);
    let window = args
        .get("window")
        .and_then(Value::as_u64)
        .map(|w| w.clamp(1, 100) as usize);
    let mut cmp =
        ctx.app
            .compare_boots(before, after, baseline, window, SyncPolicy::SyncBeforeRead)?;
    sanitize_comparison(&mut cmp, &ctx.privacy);
    Ok(serde_json::to_value(cmp)?)
}

fn call_get_slowdown_ranking<H: BootTimeHost>(
    args: &Value,
    ctx: &AppContext<'_, H>,
) -> Result<Value, CliError> {
    let limit_boots = args
        .get("limit_boots")
        .and_then(Value::as_u64)
        .unwrap_or(10)
        .clamp(1, 1000) as usize;
    let top = args
        .get("top")
        .and_then(Value::as_u64)
        .unwrap_or(15)
        .clamp(1, 200) as usize;
    let mut ranking = ctx.app.get_slowdown_ranking(Some(limit_boots), Some(top))?;
    for entry in &mut ranking {
        entry.display_name = sanitize_text(&entry.display_name, &ctx.privacy);
        entry.key = sanitize_text(&entry.key, &ctx.privacy);
    }
    Ok(json!({
        "limit_boots": limit_boots,
        "entries": ranking,
    }))
}

fn call_list_startup_items<H: BootTimeHost>(
    args: &Value,
    ctx: &AppContext<'_, H>,
) -> Result<Value, CliError> {
    let include_advanced = args
        .get("include_advanced")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let source_filter = args.get("source_kind").and_then(Value::as_str);
    let state_filter = args.get("state").and_then(Value::as_str);
    let mut inventory = ctx.app.list_startup_items(include_advanced)?;
    let mut items = filter_startup_inventory(&inventory, source_filter, state_filter)?;
    for item in &mut items {
        sanitize_startup_item(item, &ctx.privacy);
    }
    for src in &mut inventory.sources {
        if let Some(msg) = src.error_message.as_mut() {
            *msg = sanitize_text(msg, &ctx.privacy);
        }
    }
    Ok(json!({
        "scanned_at_utc": inventory.scanned_at_utc,
        "include_advanced": inventory.include_advanced,
        "sources": inventory.sources.iter().map(|s| json!({
            "source_id": s.source_id,
            "source_kind": s.source_kind,
            "tier": s.tier,
            "status": s.status,
            "item_count": s.items.len(),
            "error_message": s.error_message,
        })).collect::<Vec<_>>(),
        "items": items,
    }))
}

fn call_list_change_history<H: BootTimeHost>(
    args: &Value,
    ctx: &AppContext<'_, H>,
) -> Result<Value, CliError> {
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 1000) as usize;
    let mut baselines = ctx.app.list_change_history(Some(limit))?;
    for b in &mut baselines {
        b.startup_item_name = sanitize_text(&b.startup_item_name, &ctx.privacy);
        if let Some(note) = b.note.as_mut() {
            *note = sanitize_text(note, &ctx.privacy);
        }
    }
    Ok(json!({
        "baselines": baselines,
    }))
}

fn sanitize_acl_status(acl: &mut AclStatus, privacy: &PrivacyContext) {
    if let Some(msg) = acl.message.as_mut() {
        *msg = sanitize_text(msg, privacy);
    }
}

fn sanitize_attribution(attr: &mut StartupAttribution, privacy: &PrivacyContext) {
    sanitize_attribution_part(&mut attr.pre_desktop, privacy);
    sanitize_attribution_part(&mut attr.post_desktop, privacy);
}

fn sanitize_attribution_part(part: &mut AttributionPart, privacy: &PrivacyContext) {
    for cmd in &mut part.commands {
        cmd.command = redact_command_args(&cmd.command, privacy);
        if let Some(exe) = cmd.executable_path.as_mut() {
            *exe = sanitize_path(exe, privacy);
        }
    }
}

fn sanitize_startup_item(item: &mut StartupItem, privacy: &PrivacyContext) {
    item.command = redact_command_args(&item.command, privacy);
    item.location = sanitize_text(&item.location, privacy);
    if let Some(exe) = item.executable_path.as_mut() {
        *exe = sanitize_path(exe, privacy);
    }
    if let Some(desc) = item.description.as_mut() {
        *desc = sanitize_text(desc, privacy);
    }
}

fn sanitize_comparison(cmp: &mut BootComparison, privacy: &PrivacyContext) {
    if let Some(diff) = cmp.startup_diff.as_mut() {
        sanitize_diff(diff, privacy);
    }
}

fn sanitize_diff(diff: &mut StartupInventoryDiff, privacy: &PrivacyContext) {
    for list in [
        &mut diff.added,
        &mut diff.removed,
        &mut diff.enabled,
        &mut diff.disabled,
    ] {
        for item in list {
            sanitize_startup_item(item, privacy);
        }
    }
}

/// Sanitizes both standalone paths (via `boottime_core::privacy::sanitize_path`) and paths embedded
/// inside display strings such as `"Friendly Name (C:\Users\Alice\...)"` or error messages.
fn sanitize_text(input: &str, privacy: &PrivacyContext) -> String {
    let mut out = sanitize_path(input, privacy);

    let mut prefixes: Vec<(&str, &str)> = Vec::new();
    if let Some(p) = privacy.local_app_data.as_deref() {
        prefixes.push((p, "%LOCALAPPDATA%"));
    }
    if let Some(p) = privacy.app_data.as_deref() {
        prefixes.push((p, "%APPDATA%"));
    }
    if let Some(p) = privacy.user_profile.as_deref() {
        prefixes.push((p, "%USERPROFILE%"));
    }
    prefixes.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));

    for (raw_prefix, replacement) in prefixes {
        let prefix = raw_prefix.trim_end_matches(['\\', '/']);
        if !prefix.is_empty() {
            out = replace_all_case_insensitive(&out, prefix, replacement);
        }
    }

    out = redact_embedded_user_dirs(&out);
    out
}

fn replace_all_case_insensitive(input: &str, needle: &str, replacement: &str) -> String {
    let needle_chars: Vec<char> = needle.chars().collect();
    if needle_chars.is_empty() {
        return input.to_string();
    }

    let input_chars: Vec<(usize, char)> = input.char_indices().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < input_chars.len() {
        let mut matched = false;
        if i + needle_chars.len() <= input_chars.len() {
            let mut ok = true;
            for (k, &nc) in needle_chars.iter().enumerate() {
                let ic = input_chars[i + k].1;
                let sep_match = (nc == '\\' || nc == '/') && (ic == '\\' || ic == '/');
                if !sep_match && !ic.eq_ignore_ascii_case(&nc) {
                    ok = false;
                    break;
                }
            }
            if ok {
                let at_end = i + needle_chars.len() == input_chars.len();
                let next_is_boundary = at_end
                    || matches!(
                        input_chars[i + needle_chars.len()].1,
                        '\\' | '/' | '"' | '\'' | ')' | ' ' | '\t' | ',' | ';'
                    );
                if next_is_boundary {
                    out.push_str(replacement);
                    i += needle_chars.len();
                    matched = true;
                }
            }
        }

        if !matched {
            out.push(input_chars[i].1);
            i += 1;
        }
    }

    out
}

fn redact_embedded_user_dirs(input: &str) -> String {
    const BUILTIN: &[&str] = &["public", "default", "default user", "all users", "<user>"];
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut pos = 0;

    while pos < input.len() {
        let rel = lower[pos..]
            .find(":\\users\\")
            .or_else(|| lower[pos..].find(":/users/"));
        let Some(found) = rel else {
            out.push_str(&input[pos..]);
            break;
        };
        let drive_idx = pos + found;
        let user_start = drive_idx + ":\\users\\".len();
        out.push_str(&input[pos..user_start]);

        let rest = &input[user_start..];
        let user_end_rel = rest
            .find(['\\', '/', '"', '\'', ')', ' ', '\t'])
            .unwrap_or(rest.len());
        let username = &rest[..user_end_rel];
        if !username.is_empty() && !BUILTIN.iter().any(|b| username.eq_ignore_ascii_case(b)) {
            out.push_str("<user>");
        } else {
            out.push_str(username);
        }
        pos = user_start + user_end_rel;
    }

    out
}
