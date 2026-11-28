use crate::app_state::SessionHistory;
use crate::database::DbState;
use crate::error::{AppError, AppResult};
use crate::global_state::{acquire_blur_guard, release_blur_guard};
use crate::infrastructure::repository::clipboard_repo::ClipboardRepository;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Manager, State, WebviewWindow};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Threading::CREATE_NEW_CONSOLE;
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDCANCEL, IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MB_SETFOREGROUND,
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shell {
    Cmd,
    PowerShell,
    Bash,
}

impl Shell {
    fn label(self) -> &'static str {
        match self {
            Self::Cmd => "CMD",
            Self::PowerShell => "Windows PowerShell",
            Self::Bash => "Git Bash",
        }
    }
}

fn command_source(content: &str) -> Option<(Shell, &str)> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    // Keep the native preview readable and reject characters shells and Win32 may parse differently.
    if content.chars().any(|c| {
        (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    }) {
        return None;
    }

    let (shell, source) = if let Some(fenced) = content.trim().strip_prefix("```") {
        let (language, payload) = fenced.split_once('\n')?;
        let (body, end) = payload.rsplit_once('\n')?;
        if end.trim() != "```" {
            return None;
        }
        let shell = match language.trim().to_ascii_lowercase().as_str() {
            "cmd" | "bat" | "batch" | "dosbatch" => Shell::Cmd,
            "powershell" | "ps1" => Shell::PowerShell,
            "bash" | "sh" | "shell" => Shell::Bash,
            _ => return None,
        };
        // Include the line ending before the closing fence (e.g. a Bash continued line).
        (shell, &payload[..body.len() + 1])
    } else {
        let trimmed = content.trim();
        let first_line = trimmed.lines().next()?;
        let shell = if matches!(first_line, "#!/bin/bash" | "#!/usr/bin/env bash") {
            Shell::Bash
        } else {
            // Unmarked multiline text could be documentation or transcripts.
            if trimmed.contains(['\n', '\r']) {
                return None;
            }
            classify_command(trimmed)?
        };
        (shell, content)
    };

    let source = if shell == Shell::Cmd {
        // cmd /s /k accepts one command line, including && and pipes.
        let line = source.trim_matches(['\r', '\n']);
        if line.contains(['\r', '\n']) || line.encode_utf16().count() > 8000 {
            return None;
        }
        line
    } else {
        source
    };
    if source.trim().is_empty() || source.split("\r\n").any(|line| line.contains('\r')) {
        return None;
    }
    Some((shell, source))
}

fn classify_command(line: &str) -> Option<Shell> {
    let mut words = line.split_ascii_whitespace();
    let head = words.next()?.to_ascii_lowercase();
    if matches!(
        head.as_str(),
        "dir"
            | "ipconfig"
            | "tasklist"
            | "taskkill"
            | "systeminfo"
            | "where.exe"
            | "chcp"
            | "robocopy"
            | "xcopy"
            | "ver"
            | "whoami"
            | "echo"
    ) || (matches!(
        head.as_str(),
        "git" | "npm" | "pnpm" | "yarn" | "winget" | "docker" | "python" | "node"
    ) && words.next().is_some())
    {
        return Some(Shell::Cmd);
    }
    if head.starts_with("$env:") || matches!(head.as_str(), "$psversiontable" | "$pwd") {
        return Some(Shell::PowerShell);
    }
    if let Some((verb, noun)) = head.split_once('-') {
        if matches!(
            verb,
            "get"
                | "set"
                | "new"
                | "remove"
                | "clear"
                | "copy"
                | "move"
                | "rename"
                | "test"
                | "write"
                | "read"
                | "out"
                | "invoke"
                | "start"
                | "stop"
                | "restart"
                | "select"
                | "where"
                | "format"
                | "convertto"
                | "convertfrom"
                | "import"
                | "export"
                | "foreach"
                | "resolve"
                | "join"
                | "split"
                | "add"
                | "enable"
                | "disable"
                | "update"
                | "install"
        ) && !noun.is_empty()
            && noun.bytes().all(|byte| byte.is_ascii_alphanumeric())
        {
            return Some(Shell::PowerShell);
        }
    }
    if matches!(
        head.as_str(),
        "ls" | "pwd"
            | "grep"
            | "sed"
            | "awk"
            | "chmod"
            | "chown"
            | "sudo"
            | "printf"
            | "cat"
            | "head"
            | "tail"
            | "which"
            | "uname"
            | "touch"
            | "curl"
            | "wget"
            | "find"
    ) {
        return Some(Shell::Bash);
    }
    None
}

fn load_text(state: &DbState, session: &SessionHistory, id: i64) -> AppResult<Option<String>> {
    let entry = if id < 0 {
        session
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|row| row.id == id)
            .map(|row| (row.content.clone(), row.content_type.clone()))
    } else {
        state
            .repo
            .get_entry_content_full(id)
            .map_err(AppError::Database)?
    };
    Ok(entry.and_then(|(content, kind)| {
        matches!(kind.as_str(), "text" | "code" | "rich_text").then_some(content)
    }))
}

#[tauri::command]
pub fn detect_clipboard_shell(
    state: State<'_, DbState>,
    session: State<'_, SessionHistory>,
    id: i64,
) -> AppResult<Option<Shell>> {
    Ok(load_text(&state, &session, id)?
        .and_then(|text| command_source(&text).map(|(shell, _)| shell)))
}

#[tauri::command]
pub async fn run_clipboard_command(
    window: WebviewWindow,
    state: State<'_, DbState>,
    session: State<'_, SessionHistory>,
    id: i64,
    shell: Shell,
    language: String,
) -> AppResult<()> {
    if window.label() != "main" {
        return Err(AppError::Validation("Clipboard window required".into()));
    }
    let text = load_text(&state, &session, id)?;
    let Some((_, source)) = text
        .as_deref()
        .and_then(command_source)
        .filter(|(kind, _)| *kind == shell)
    else {
        return Err(AppError::Validation("clipboard_command_changed".into()));
    };
    let source = if shell == Shell::Bash {
        source.replace("\r\n", "\n")
    } else {
        source.to_owned()
    };
    let home = window.app_handle().path().home_dir()?;
    let hwnd = window.hwnd()?.0 as usize;
    tauri::async_runtime::spawn_blocking(move || {
        let mut command = terminal_command(shell, &source)?;
        if confirm_command(HWND(hwnd as _), shell, &home, &source, &language)? {
            command
                .current_dir(home)
                .creation_flags(CREATE_NEW_CONSOLE.0)
                .spawn()?;
        }
        Ok(())
    })
    .await
    .map_err(|err| AppError::Internal(err.to_string()))?
}

fn confirm_command(
    hwnd: HWND,
    shell: Shell,
    home: &Path,
    source: &str,
    language: &str,
) -> AppResult<bool> {
    const GUARD: &str = "clipboard-command-confirmation";
    static OPEN: AtomicBool = AtomicBool::new(false);
    if OPEN.swap(true, Ordering::AcqRel) {
        return Ok(false);
    }
    let shell = shell.label();
    let admin = super::system_cmd::check_is_admin();
    let (title, folder, elevated, action) = match language {
        "zh" => (
            format!("在 {shell} 中运行命令"),
            "工作目录",
            "（管理员权限）",
            "选择「确定」执行以下命令。",
        ),
        "tw" => (
            format!("在 {shell} 中執行命令"),
            "工作目錄",
            "（系統管理員權限）",
            "選擇「確定」執行以下命令。",
        ),
        _ => (
            format!("Run command in {shell}"),
            "Working directory",
            " (administrator)",
            "Choose OK to execute the following command.",
        ),
    };
    let title = wide(&format!(
        "TieZ · {title}{}",
        if admin { elevated } else { "" }
    ));
    let message = wide(&format!(
        "{action}\n{folder}: {}\n\n{source}",
        home.display()
    ));
    acquire_blur_guard(GUARD);
    // The native dialog owns authorization. IPC callers cannot bypass it or alter the displayed source.
    let result = unsafe {
        MessageBoxW(
            Some(hwnd),
            PCWSTR(message.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND,
        )
    };
    release_blur_guard(GUARD);
    OPEN.store(false, Ordering::Release);
    match result {
        IDOK => Ok(true),
        IDCANCEL => Ok(false),
        _ => Err(AppError::Internal(
            "Could not show command confirmation".into(),
        )),
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn system_directory() -> AppResult<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut buffer = [0; 260];
    let len = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err(AppError::IO(
            "Could not find the Windows system directory".into(),
        ));
    }
    Ok(std::ffi::OsString::from_wide(&buffer[..len]).into())
}

fn git_bash() -> Option<PathBuf> {
    use winreg::{
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
        RegKey,
    };
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .filter_map(|hive| {
            RegKey::predef(hive)
                .open_subkey(r"SOFTWARE\GitForWindows")
                .ok()?
                .get_value::<String, _>("InstallPath")
                .ok()
                .map(PathBuf::from)
        })
        .chain(std::env::var_os("ProgramFiles").map(|dir| PathBuf::from(dir).join("Git")))
        .chain(std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join(r"Programs\Git")))
        .map(|root| root.join(r"bin\bash.exe"))
        .find(|path| path.is_absolute() && path.is_file())
}

fn terminal_command(shell: Shell, source: &str) -> AppResult<Command> {
    let command = match shell {
        Shell::Cmd => {
            let mut command = Command::new(system_directory()?.join("cmd.exe"));
            // cmd.exe uses its own command-line parser and /s strips the outer quotes.
            command
                .args(["/d", "/s", "/k"])
                .raw_arg(format!("\"{source}\""));
            command
        }
        Shell::PowerShell => {
            let mut command =
                Command::new(system_directory()?.join(r"WindowsPowerShell\v1.0\powershell.exe"));
            let utf16: Vec<u8> = source.encode_utf16().flat_map(u16::to_le_bytes).collect();
            command
                .args(["-NoLogo", "-NoProfile", "-NoExit", "-EncodedCommand"])
                .arg(STANDARD.encode(utf16));
            command
        }
        Shell::Bash => {
            let bash = git_bash()
                .ok_or_else(|| AppError::Validation("clipboard_command_bash_missing".into()))?;
            let mut command = Command::new(bash);
            command.args([
                "--noprofile",
                "--norc",
                "-c",
                r#""$BASH" --noprofile --norc -c "$1"; exec "$BASH" --noprofile --norc -i"#,
                "tiez",
                source,
            ]);
            command
        }
    };
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_commands_and_explicit_fences() {
        let cases = [
            ("ipconfig /all", Shell::Cmd, "ipconfig /all"),
            ("git status", Shell::Cmd, "git status"),
            (
                "Get-Process | Select-Object -First 5",
                Shell::PowerShell,
                "Get-Process | Select-Object -First 5",
            ),
            ("ls -la", Shell::Bash, "ls -la"),
            (
                "```cmd\r\necho one && echo two\r\n```",
                Shell::Cmd,
                "echo one && echo two",
            ),
            (
                "```bash\nvalue='a & b'\nprintf '%s\\n' \"$value\"\n```",
                Shell::Bash,
                "value='a & b'\nprintf '%s\\n' \"$value\"\n",
            ),
            (
                "```ps1\n$x = '测试'\nWrite-Output $x\n```",
                Shell::PowerShell,
                "$x = '测试'\nWrite-Output $x\n",
            ),
        ];
        for (text, shell, source) in cases {
            assert_eq!(command_source(text), Some((shell, source)));
        }
    }

    #[test]
    fn skips_prose_terminal_transcripts_and_unsupported_code() {
        for text in [
            "Read the clipboard history",
            "https://example.org",
            "> git status",
            "git status\nOn branch master",
            "```python\nprint('one')\n```",
            "```bash\necho one\n```\nMore text",
            "```cmd\necho one\necho two\n```",
            "echo one\0echo two",
            "echo \u{202e}hidden",
        ] {
            assert_eq!(command_source(text), None, "{text:?}");
        }
    }

    #[test]
    fn passes_quotes_and_shell_operators_to_cmd_and_powershell() {
        let cases = [
            (
                Shell::Cmd,
                r#"echo "TieZ & CMD"&&echo second&exit"#,
                "\"TieZ & CMD\"\r\nsecond",
            ),
            (
                Shell::PowerShell,
                "Write-Output ('TieZ & PS ' + [int][char]'中'); exit",
                "TieZ & PS 20013",
            ),
        ];
        for (shell, source, expected) in cases {
            let output = terminal_command(shell, source).unwrap().output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                stdout.contains(expected),
                "{shell:?}: {stdout:?}; {:?}",
                output.stderr
            );
        }
    }

    #[test]
    fn passes_multiline_source_as_one_argument_to_git_bash_when_installed() {
        if git_bash().is_none() {
            return;
        }
        let source = "value='TieZ & $HOME \"literal\"'\nprintf '%s\\n' \"$value\"";
        let output = terminal_command(Shell::Bash, source)
            .unwrap()
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("TieZ & $HOME \"literal\""),
            "{stdout:?}; {:?}",
            output.stderr
        );
    }
}
