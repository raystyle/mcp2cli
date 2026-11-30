//! Small platform shims.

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
}

#[cfg(windows)]
pub(crate) use windows::NonInheritableStdio;
