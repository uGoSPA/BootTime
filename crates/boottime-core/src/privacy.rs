use crate::startup::split_command_and_args;

/// User-specific path prefixes used to redact PII from exported or MCP responses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivacyContext {
    pub user_profile: Option<String>,
    pub local_app_data: Option<String>,
    pub app_data: Option<String>,
}

impl PrivacyContext {
    /// Builds a privacy context from standard Windows environment variables if present.
    pub fn from_env() -> Self {
        Self {
            user_profile: std::env::var("USERPROFILE").ok().filter(|s| !s.is_empty()),
            local_app_data: std::env::var("LOCALAPPDATA").ok().filter(|s| !s.is_empty()),
            app_data: std::env::var("APPDATA").ok().filter(|s| !s.is_empty()),
        }
    }
}

const BUILTIN_USERS_DIRS: &[&str] = &["public", "default", "default user", "all users"];

/// Sanitizes filesystem paths using Argus-style environment-variable and placeholder redaction:
///
/// - Current user `LOCALAPPDATA`, `APPDATA`, and `USERPROFILE` prefixes (case-insensitive, longest
///   match first) are replaced with `%LOCALAPPDATA%`, `%APPDATA%`, and `%USERPROFILE%`.
/// - Other users' `<drive>:\Users\<other>\...` paths are replaced with `<drive>:\Users\<user>\...`
///   (leaving built-in folders such as `Public` and `Default` intact).
/// - UNC paths `\\server\share\...` are replaced with `\\<host>\share\...` (leaving `\\?\` and
///   `\\.\` device prefixes untouched).
pub fn sanitize_path(input: &str, ctx: &PrivacyContext) -> String {
    let mut out = input.to_string();

    let mut prefixes: Vec<(&str, &str)> = Vec::new();
    if let Some(p) = ctx.local_app_data.as_deref() {
        prefixes.push((p, "%LOCALAPPDATA%"));
    }
    if let Some(p) = ctx.app_data.as_deref() {
        prefixes.push((p, "%APPDATA%"));
    }
    if let Some(p) = ctx.user_profile.as_deref() {
        prefixes.push((p, "%USERPROFILE%"));
    }
    // Longest prefix first so %LOCALAPPDATA% / %APPDATA% win over %USERPROFILE%.
    prefixes.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));

    for (prefix, replacement) in prefixes {
        out = replace_prefix_case_insensitive(&out, prefix, replacement);
    }

    out = redact_other_user_dirs(&out);
    out = redact_unc_hosts(&out);
    out
}

/// Sanitizes a command line for MCP/diagnostic responses by sanitizing its executable path and
/// replacing any trailing arguments with `<args redacted>`.
pub fn redact_command_args(command: &str, ctx: &PrivacyContext) -> String {
    let (exe_opt, args_opt) = split_command_and_args(command);
    let Some(exe) = exe_opt else {
        return String::new();
    };
    let sanitized_exe = sanitize_path(&exe, ctx);
    match args_opt {
        Some(_) => format!("{sanitized_exe} <args redacted>"),
        None => sanitized_exe,
    }
}

fn replace_prefix_case_insensitive(input: &str, raw_prefix: &str, replacement: &str) -> String {
    let prefix = raw_prefix.trim_end_matches(['\\', '/']);
    if prefix.is_empty() {
        return input.to_string();
    }

    let mut input_chars = input.char_indices().peekable();
    let prefix_chars = prefix.chars();

    for pc in prefix_chars {
        let Some((_, ic)) = input_chars.next() else {
            return input.to_string();
        };
        let sep_match = (pc == '\\' || pc == '/') && (ic == '\\' || ic == '/');
        if !sep_match && !chars_eq_ignore_case(ic, pc) {
            return input.to_string();
        }
    }

    match input_chars.peek() {
        None => replacement.to_string(),
        Some(&(idx, next_ch)) if next_ch == '\\' || next_ch == '/' => {
            format!("{}{}", replacement, &input[idx..])
        }
        Some(_) => input.to_string(),
    }
}

fn chars_eq_ignore_case(a: char, b: char) -> bool {
    a.to_lowercase().eq(b.to_lowercase())
}

fn redact_other_user_dirs(input: &str) -> String {
    let bytes = input.as_bytes();
    if bytes.len() < 10 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return input.to_string();
    }
    let sep = bytes[2];
    if sep != b'\\' && sep != b'/' {
        return input.to_string();
    }
    let after_drive = &input[3..];
    let lower_after = after_drive.to_ascii_lowercase();
    if !lower_after.starts_with("users\\") && !lower_after.starts_with("users/") {
        return input.to_string();
    }

    let user_start = 3 + "users\\".len();
    let rest = &input[user_start..];
    let user_end_rel = rest.find(['\\', '/']).unwrap_or(rest.len());
    let username = &rest[..user_end_rel];
    if username.is_empty()
        || username == "<user>"
        || BUILTIN_USERS_DIRS
            .iter()
            .any(|b| username.eq_ignore_ascii_case(b))
    {
        return input.to_string();
    }

    format!(
        "{}<user>{}",
        &input[..user_start],
        &input[user_start + user_end_rel..]
    )
}

fn redact_unc_hosts(input: &str) -> String {
    let (sep, rest) = if let Some(r) = input.strip_prefix("\\\\") {
        ("\\", r)
    } else if let Some(r) = input.strip_prefix("//") {
        ("/", r)
    } else {
        return input.to_string();
    };

    // Preserve Windows extended-length/device prefixes (\\?\ and \\.\).
    if rest.starts_with("?\\")
        || rest.starts_with(".\\")
        || rest.starts_with("?/")
        || rest.starts_with("./")
    {
        return input.to_string();
    }

    let Some(host_end) = rest.find(['\\', '/']) else {
        return input.to_string();
    };
    let host = &rest[..host_end];
    if host.is_empty() || host == "<host>" {
        return input.to_string();
    }

    format!("{sep}{sep}<host>{}", &rest[host_end..])
}
