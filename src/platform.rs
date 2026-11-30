//! Small platform shims.

/// Default user-level install directory for the mcp2cli binary.
/// Windows: `%LOCALAPPDATA%\Programs\mcp2cli` (herdr-core / VSCode user-install
/// convention — no admin rights, uninstall = delete the directory).
/// Unix: `~/.local/bin` (distribution default-PATH convention).
pub fn default_install_dir() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return std::path::Path::new(&local)
                .join("Programs")
                .join("mcp2cli");
        }
        // LOCALAPPDATA unset (rare, service contexts): fall back to the
        // user profile's AppData\Local.
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return std::path::Path::new(&profile)
                .join("AppData")
                .join("Local")
                .join("Programs")
                .join("mcp2cli");
        }
    }
    #[cfg(unix)]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return std::path::Path::new(&home).join(".local").join("bin");
        }
    }
    std::path::PathBuf::from(".")
}

/// Register `dir` on the user PATH. Windows writes HKCU\Environment via the
/// registry API and broadcasts WM_SETTINGCHANGE so new terminals pick it up
/// (never `setx`: it truncates values at 1024 chars — a known way to destroy
/// a long PATH). Unix is a no-op — `~/.local/bin` is on the default PATH of
/// every mainstream distribution; return a hint line instead.
pub fn add_to_user_path(dir: &std::path::Path) -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        windows::add_to_user_path(dir).map(|_| None)
    }
    #[cfg(unix)]
    {
        let _ = dir;
        Ok(Some(format!(
            "add {} to your shell's PATH (e.g. ~/.bashrc) if it is not already there",
            dir.display()
        )))
    }
}

/// Remove the PATH entry that points at `dir`. Windows edits HKCU\Environment
/// (only removing the exact entry) and broadcasts WM_SETTINGCHANGE. Unix is
/// a no-op (nothing was written there).
pub fn remove_from_user_path(dir: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::remove_from_user_path(dir)
    }
    #[cfg(unix)]
    {
        let _ = dir;
        Ok(())
    }
}

#[cfg(windows)]
pub(crate) mod windows {
    //! RAII guard that marks the current process's std handles
    //! non-inheritable for the guard's lifetime (wez/EleDo precedent:
    //! `SetHandleInformation(HANDLE_FLAG_INHERIT, 0)`).
    //!
    //! Why: spawning a long-lived child (the daemon) with
    //! `bInheritHandles=true` passes *every* inheritable handle to it. If
    //! our own stdout/stderr are capture pipes, the child's inherited write
    //! ends keep the pipes open after we exit, and whoever reads us to EOF
    //! (tests, shell `$(...)` capture) blocks forever. `Stdio::null()` on
    //! the child replaces only its three standard slots — it does not stop
    //! this handle-table leak.
    pub(crate) struct NonInheritableStdio {
        restored: Vec<(std::os::windows::io::RawHandle, u32)>,
    }

    impl NonInheritableStdio {
        pub(crate) fn new() -> Option<Self> {
            use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
            use windows_sys::Win32::System::Console::{
                GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
            };

            let whichs = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
            let mut restored = Vec::new();
            unsafe {
                for which in whichs {
                    let handle = GetStdHandle(which);
                    if handle.is_null() || handle as usize == usize::MAX {
                        continue;
                    }
                    if SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) == 0 {
                        continue; // could not flip; leave as is
                    }
                    // Conservative: assume the inherit bit was set and
                    // restore it on drop. Restoring an unset bit is
                    // harmless — the handle dies with the process anyway.
                    restored.push((handle, HANDLE_FLAG_INHERIT));
                }
            }
            Some(Self { restored })
        }
    }

    impl Drop for NonInheritableStdio {
        fn drop(&mut self) {
            use windows_sys::Win32::Foundation::HANDLE_FLAG_INHERIT;
            use windows_sys::Win32::Foundation::SetHandleInformation;
            unsafe {
                for (handle, flags) in self.restored.drain(..) {
                    SetHandleInformation(handle, HANDLE_FLAG_INHERIT, flags);
                }
            }
        }
    }

    /// Append `dir` to the user PATH in HKCU\Environment if not already
    /// present, then broadcast WM_SETTINGCHANGE so new terminals see it.
    /// Uses RegGetValue/RegSetValueExW directly — never `setx`, whose
    /// 1024-char truncation can destroy a long PATH.
    pub(super) fn add_to_user_path(dir: &std::path::Path) -> Result<(), String> {
        let dir = dir.to_string_lossy();
        let existing = read_user_path()?;
        if path_contains(&existing, &dir) {
            return Ok(());
        }
        let merged = if existing.is_empty() {
            dir.into_owned()
        } else {
            format!("{existing};{dir}")
        };
        write_user_path(&merged)?;
        broadcast_setting_change();
        Ok(())
    }

    /// Remove the exact PATH entry naming `dir` (only that entry), then
    /// broadcast WM_SETTINGCHANGE. Missing entry is success.
    pub(super) fn remove_from_user_path(dir: &std::path::Path) -> Result<(), String> {
        let dir = dir.to_string_lossy().into_owned();
        let existing = read_user_path()?;
        // Drop *only* entries naming `dir`; every other segment — including
        // empty ones (a trailing `;` is part of the user's PATH shape) — is
        // preserved, so an uninstall restores a pre-install PATH byte for
        // byte.
        let kept: Vec<&str> = existing
            .split(';')
            .filter(|entry| !entry.eq_ignore_ascii_case(&dir))
            .collect();
        let merged = kept.join(";");
        if merged == existing {
            return Ok(());
        }
        write_user_path(&merged)?;
        broadcast_setting_change();
        Ok(())
    }

    fn read_user_path() -> Result<String, String> {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW, RegOpenKeyExW,
        };
        let subkey: Vec<u16> = "Environment\0".encode_utf16().collect();
        let value: Vec<u16> = "Path\0".encode_utf16().collect();
        let mut key = std::ptr::null_mut();
        let status =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut key) };
        if status != ERROR_SUCCESS {
            return Err(format!("failed to open HKCU\\Environment (code {status})"));
        }
        // RegGetValueW sizes in *bytes*, including the NUL, on input.
        let mut buf = [0u16; 32768];
        let mut bytes = (buf.len() * std::mem::size_of::<u16>()) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        unsafe { RegCloseKey(key) };
        if status != ERROR_SUCCESS {
            // PATH not set at all → treat as empty.
            return Ok(String::new());
        }
        let chars = (bytes as usize) / std::mem::size_of::<u16>();
        let chars = chars.min(buf.len());
        let end = buf[..chars].iter().position(|&c| c == 0).unwrap_or(chars);
        Ok(String::from_utf16_lossy(&buf[..end]))
    }

    fn write_user_path(value: &str) -> Result<(), String> {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegCreateKeyW, RegOpenKeyExW,
            RegSetValueExW,
        };
        let subkey: Vec<u16> = "Environment\0".encode_utf16().collect();
        let mut key = std::ptr::null_mut();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut key,
            )
        };
        if status != ERROR_SUCCESS {
            // Key normally exists; create it if a stripped environment lacks it.
            let mut created = std::ptr::null_mut();
            let status = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, subkey.as_ptr(), &mut created) };
            if status != ERROR_SUCCESS {
                return Err(format!("failed to open HKCU\\Environment (code {status})"));
            }
            key = created;
        }
        let mut data: Vec<u16> = value.encode_utf16().collect();
        data.push(0);
        let value_name: Vec<u16> = "Path\0".encode_utf16().collect();
        let status = unsafe {
            RegSetValueExW(
                key,
                value_name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * std::mem::size_of::<u16>()) as u32,
            )
        };
        unsafe { RegCloseKey(key) };
        if status != ERROR_SUCCESS {
            return Err(format!(
                "failed to write HKCU\\Environment\\Path (code {status})"
            ));
        }
        Ok(())
    }

    /// WM_SETTINGCHANGE broadcast so running Explorers (and thus newly
    /// opened terminals) reload the user environment.
    fn broadcast_setting_change() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
        };
        let message: Vec<u16> = "Environment\0".encode_utf16().collect();
        let lparam = message.as_ptr() as isize;
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                lparam,
                SMTO_ABORTIFHUNG,
                2000,
                std::ptr::null_mut(),
            );
        }
    }

    /// Case-insensitive PATH entry membership (Windows PATH is case-
    /// insensitive; entries are `;`-separated, quotes optional).
    fn path_contains(path_value: &str, entry: &str) -> bool {
        path_value
            .split(';')
            .map(|e| e.trim_matches('"'))
            .any(|e| e.eq_ignore_ascii_case(entry))
    }
}

#[cfg(windows)]
pub(crate) use windows::NonInheritableStdio;
