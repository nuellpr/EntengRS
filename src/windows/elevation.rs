use std::ffi::OsStr;
use std::io::{BufRead, BufReader};
use std::os::windows::ffi::OsStrExt;
use std::process::{Command, Stdio};
use std::sync::mpsc;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject, INFINITE,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, ShellExecuteW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ElevationError {
    #[error("validasi parameter gagal: {0}")]
    ValidationFailed(String),
    #[error("persetujuan UAC ditolak oleh pengguna")]
    UacDenied,
    #[error("gagal menjalankan proses ter-elevasi: {0}")]
    ExecutionFailed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidatedActionRequest {
    pub action_key: String,
    pub executable: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub trait CommandRunner: Send + Sync {
    fn run(&self, executable: &str, args: &[String]) -> Result<CommandOutput, ElevationError>;

    /// Runs a command and invokes `on_line(line, is_stderr)` for every output line as it
    /// arrives. The default implementation falls back to buffered `run` (used by mocks).
    fn run_streaming(
        &self,
        executable: &str,
        args: &[String],
        on_line: &mut dyn FnMut(&str, bool),
    ) -> Result<CommandOutput, ElevationError> {
        let output = self.run(executable, args)?;
        for line in output.stdout.lines() {
            on_line(line, false);
        }
        for line in output.stderr.lines() {
            on_line(line, true);
        }
        Ok(output)
    }

    /// Launches a process without waiting for it to exit. Used for long-lived GUI
    /// processes such as `explorer.exe`, where `run` would block until the shell exits.
    fn spawn_detached(&self, executable: &str, args: &[String]) -> Result<(), ElevationError> {
        std::process::Command::new(executable)
            .args(args)
            .spawn()
            .map(|_| ())
            .map_err(|e| ElevationError::ExecutionFailed(e.to_string()))
    }
}

#[derive(Debug, Default, Clone)]
pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(&self, executable: &str, args: &[String]) -> Result<CommandOutput, ElevationError> {
        let output = Command::new(executable)
            .args(args)
            .output()
            .map_err(|e| ElevationError::ExecutionFailed(e.to_string()))?;
        Ok(CommandOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }

    fn run_streaming(
        &self,
        executable: &str,
        args: &[String],
        on_line: &mut dyn FnMut(&str, bool),
    ) -> Result<CommandOutput, ElevationError> {
        let mut child = Command::new(executable)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| ElevationError::ExecutionFailed(e.to_string()))?;

        let (tx, rx) = mpsc::channel::<(bool, String)>();
        let stdout_reader = child.stdout.take().map(|stdout| {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    let _ = tx.send((false, line));
                }
            })
        });
        let stderr_reader = child.stderr.take().map(|stderr| {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    let _ = tx.send((true, line));
                }
            })
        });
        drop(tx);

        let mut stdout = String::new();
        let mut stderr = String::new();
        for (is_stderr, line) in rx {
            if is_stderr {
                stderr.push_str(&line);
                stderr.push('\n');
            } else {
                stdout.push_str(&line);
                stdout.push('\n');
            }
            on_line(&line, is_stderr);
        }
        if let Some(handle) = stdout_reader {
            let _ = handle.join();
        }
        if let Some(handle) = stderr_reader {
            let _ = handle.join();
        }
        let status = child
            .wait()
            .map_err(|e| ElevationError::ExecutionFailed(e.to_string()))?;
        Ok(CommandOutput {
            exit_code: status.code().unwrap_or(-1),
            stdout,
            stderr,
        })
    }
}

pub struct ParameterValidator;

const ALLOWED_ACTION_KEYS: &[&str] = &[
    "repair.sfc",
    "repair.dism",
    "repair.chkdsk_readonly",
    "repair.windows_update",
    "repair.network",
    "repair.shell",
    "repair.dns",
    "repair.utilities",
    "lightener.startup",
    "lightener.cleanup",
    "lightener.appx",
    "lightener.settings",
    "lightener.tweaks",
];

const ALLOWED_EXECUTABLES: &[&str] = &[
    "sfc.exe",
    "DISM.exe",
    "chkdsk.exe",
    "reg.exe",
    "sc.exe",
    "ipconfig.exe",
    "netsh.exe",
    "powershell.exe",
    "schtasks.exe",
    "taskkill.exe",
    "explorer.exe",
    "powercfg.exe",
];

impl ParameterValidator {
    pub fn validate(req: &ValidatedActionRequest) -> Result<(), ElevationError> {
        if !ALLOWED_ACTION_KEYS.contains(&req.action_key.as_str()) {
            return Err(ElevationError::ValidationFailed(format!(
                "action_key tidak diizinkan: {}",
                req.action_key
            )));
        }
        if !ALLOWED_EXECUTABLES
            .iter()
            .any(|e| e.eq_ignore_ascii_case(&req.executable))
        {
            return Err(ElevationError::ValidationFailed(format!(
                "executable tidak masuk daftar izin: {}",
                req.executable
            )));
        }
        for arg in &req.args {
            if Self::contains_forbidden_metachar(arg) {
                return Err(ElevationError::ValidationFailed(format!(
                    "argumen mengandung karakter terlarang: {arg}"
                )));
            }
        }
        if req.action_key == "repair.chkdsk_readonly"
            && req
                .args
                .iter()
                .any(|a| a.eq_ignore_ascii_case("/f") || a.eq_ignore_ascii_case("/r"))
        {
            return Err(ElevationError::ValidationFailed(
                "chkdsk_readonly melarang flag mutasi /f atau /r".to_string(),
            ));
        }
        Ok(())
    }

    fn contains_forbidden_metachar(s: &str) -> bool {
        s.contains(';')
            || s.contains('|')
            || s.contains('&')
            || s.contains('`')
            || s.contains("$(")
            || s.contains('>')
            || s.contains('<')
            || s.contains('\n')
            || s.contains('\r')
    }
}

/// Checks whether the current process has an elevated Administrator token.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

pub trait ElevatedLauncher: Send + Sync {
    fn launch_elevated(
        &self,
        req: &ValidatedActionRequest,
    ) -> Result<CommandOutput, ElevationError>;
}

#[derive(Debug, Default, Clone)]
pub struct WindowsElevatedLauncher;

impl ElevatedLauncher for WindowsElevatedLauncher {
    fn launch_elevated(
        &self,
        req: &ValidatedActionRequest,
    ) -> Result<CommandOutput, ElevationError> {
        ParameterValidator::validate(req)?;
        if is_elevated() {
            return SystemCommandRunner.run(&req.executable, &req.args);
        }

        let exe_path =
            std::env::current_exe().map_err(|e| ElevationError::ExecutionFailed(e.to_string()))?;
        let payload = serde_json::to_string(req)
            .map_err(|e| ElevationError::ExecutionFailed(e.to_string()))?;
        let params = format!("--elevated-worker {}", quote_windows_arg(&payload));

        let verb_w = to_wide("runas");
        let file_w = to_wide(&exe_path.to_string_lossy());
        let params_w = to_wide(&params);

        // ShellExecuteExW + SEE_MASK_NOCLOSEPROCESS lets us wait for the elevated worker
        // and read its exit code, so callers never mark an action as succeeded before it ran.
        let mut exec_info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        exec_info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        exec_info.fMask = SEE_MASK_NOCLOSEPROCESS;
        exec_info.lpVerb = verb_w.as_ptr();
        exec_info.lpFile = file_w.as_ptr();
        exec_info.lpParameters = params_w.as_ptr();
        exec_info.nShow = SW_HIDE;

        let ok = unsafe { ShellExecuteExW(&mut exec_info) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_CANCELLED {
                return Err(ElevationError::UacDenied);
            }
            return Err(ElevationError::ExecutionFailed(format!(
                "ShellExecuteExW gagal (Win32 {err})"
            )));
        }
        if exec_info.hProcess.is_null() {
            return Err(ElevationError::ExecutionFailed(
                "proses ter-elevasi tidak mengembalikan handle proses".to_string(),
            ));
        }

        let wait = unsafe { WaitForSingleObject(exec_info.hProcess, INFINITE) };
        let mut exit_code: u32 = 0;
        let got_code = unsafe { GetExitCodeProcess(exec_info.hProcess, &mut exit_code) };
        unsafe { CloseHandle(exec_info.hProcess) };
        if wait == 0xFFFF_FFFF || got_code == 0 {
            return Err(ElevationError::ExecutionFailed(
                "gagal menunggu proses ter-elevasi selesai".to_string(),
            ));
        }

        Ok(CommandOutput {
            exit_code: exit_code as i32,
            stdout: String::new(),
            stderr: String::new(),
        })
    }
}

pub fn run_elevated_worker_json(json_payload: &str) -> Result<CommandOutput, ElevationError> {
    let req: ValidatedActionRequest = serde_json::from_str(json_payload)
        .map_err(|e| ElevationError::ValidationFailed(e.to_string()))?;
    ParameterValidator::validate(&req)?;
    SystemCommandRunner.run(&req.executable, &req.args)
}

/// Relaunches the current executable with Administrator privileges via UAC prompt.
pub fn relaunch_as_administrator() -> Result<(), ElevationError> {
    relaunch_with_args_as_administrator(&[])
}

/// Relaunches the current executable with Administrator privileges and the given arguments
/// (each argument is quoted with CommandLineToArgvW rules). Used by the CLI `--elevate` flag
/// to reopen itself in a new elevated console window.
pub fn relaunch_with_args_as_administrator(args: &[String]) -> Result<(), ElevationError> {
    let exe_path =
        std::env::current_exe().map_err(|e| ElevationError::ExecutionFailed(e.to_string()))?;
    let verb_w = to_wide("runas");
    let file_w = to_wide(&exe_path.to_string_lossy());
    let params = args
        .iter()
        .map(|arg| quote_windows_arg(arg))
        .collect::<Vec<_>>()
        .join(" ");
    let params_w = if params.is_empty() {
        None
    } else {
        Some(to_wide(&params))
    };
    let params_ptr = params_w
        .as_ref()
        .map(|wide| wide.as_ptr())
        .unwrap_or(std::ptr::null());
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb_w.as_ptr(),
            file_w.as_ptr(),
            params_ptr,
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if res <= 32 {
        let err = unsafe { GetLastError() };
        if err == ERROR_CANCELLED {
            return Err(ElevationError::UacDenied);
        }
        return Err(ElevationError::ExecutionFailed(format!(
            "ShellExecuteW gagal (kode {res}, Win32 {err})"
        )));
    }
    Ok(())
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn quote_windows_arg(s: &str) -> String {
    // Follows the CommandLineToArgvW quoting rules: backslashes are only special
    // when they precede a double quote, so JSON payloads with trailing `\` stay intact.
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in s.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            out.push_str(&"\\".repeat(backslashes * 2 + 1));
            out.push('"');
            backslashes = 0;
        } else {
            if backslashes > 0 {
                out.push_str(&"\\".repeat(backslashes));
                backslashes = 0;
            }
            out.push(ch);
        }
    }
    if backslashes > 0 {
        out.push_str(&"\\".repeat(backslashes * 2));
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DenyingLauncher;
    impl ElevatedLauncher for DenyingLauncher {
        fn launch_elevated(
            &self,
            req: &ValidatedActionRequest,
        ) -> Result<CommandOutput, ElevationError> {
            ParameterValidator::validate(req)?;
            Err(ElevationError::UacDenied)
        }
    }

    #[test]
    fn parameter_validator_accepts_allowlisted_and_rejects_injection() {
        let valid = ValidatedActionRequest {
            action_key: "repair.sfc".to_string(),
            executable: "sfc.exe".to_string(),
            args: vec!["/scannow".to_string()],
        };
        assert!(ParameterValidator::validate(&valid).is_ok());

        let bad_action = ValidatedActionRequest {
            action_key: "arbitrary.script".to_string(),
            executable: "sfc.exe".to_string(),
            args: vec![],
        };
        assert!(matches!(
            ParameterValidator::validate(&bad_action),
            Err(ElevationError::ValidationFailed(_))
        ));

        let bad_arg = ValidatedActionRequest {
            action_key: "repair.sfc".to_string(),
            executable: "sfc.exe".to_string(),
            args: vec!["/scannow; whoami".to_string()],
        };
        assert!(matches!(
            ParameterValidator::validate(&bad_arg),
            Err(ElevationError::ValidationFailed(_))
        ));

        let bad_chkdsk = ValidatedActionRequest {
            action_key: "repair.chkdsk_readonly".to_string(),
            executable: "chkdsk.exe".to_string(),
            args: vec!["C:".to_string(), "/f".to_string()],
        };
        assert!(matches!(
            ParameterValidator::validate(&bad_chkdsk),
            Err(ElevationError::ValidationFailed(_))
        ));
    }

    #[test]
    fn uac_denial_returns_clean_uac_denied_error() {
        let req = ValidatedActionRequest {
            action_key: "repair.dism".to_string(),
            executable: "DISM.exe".to_string(),
            args: vec![
                "/Online".to_string(),
                "/Cleanup-Image".to_string(),
                "/RestoreHealth".to_string(),
            ],
        };
        let err = DenyingLauncher.launch_elevated(&req).unwrap_err();
        assert_eq!(err, ElevationError::UacDenied);
    }

    #[test]
    fn quote_windows_arg_roundtrips_json_payload_with_spaces_and_trailing_backslash() {
        let payload = r#"{"action_key":"lightener.settings","executable":"reg.exe","args":["add","HKCU\\Software\\Demo","/d","C:\\Path With Space\\"]}"#;
        let cmdline = format!("enteng-rs.exe {}", quote_windows_arg(payload));
        let wide = to_wide(&cmdline);
        let mut argc = 0i32;
        let argv =
            unsafe { windows_sys::Win32::UI::Shell::CommandLineToArgvW(wide.as_ptr(), &mut argc) };
        assert!(!argv.is_null(), "CommandLineToArgvW harus berhasil");
        assert_eq!(argc, 2);
        let arg_ptr = unsafe { *argv.add(1) };
        let mut len = 0usize;
        while unsafe { *arg_ptr.add(len) } != 0 {
            len += 1;
        }
        let arg = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(arg_ptr, len) });
        assert_eq!(arg, payload);
    }
}
