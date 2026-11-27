// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.

//! API keys in the system's credential store, never in a file: Windows Credential Manager,
//! the macOS keychain (`security`) or the Secret Service on Linux (`secret-tool`).
//! A connector names its key with `"credential": "Hitos/<alias>"`.

use hitos_core::{msg, Msg};

/// The stored secret, or `None` if there is none (or no credential store on this system).
pub fn get(name: &str) -> Option<String> {
    imp::get(name).filter(|s| !s.is_empty())
}

/// Stores (or replaces) a secret.
pub fn set(name: &str, value: &str) -> Result<(), Msg> {
    imp::set(name, value).map_err(|e| msg!("rt.key.store_failed", name = name, error = e))
}

/// Removes a secret; a missing one is not an error.
pub fn delete(name: &str) {
    imp::delete(name);
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct Credential {
        flags: u32,
        kind: u32,
        target_name: *mut u16,
        comment: *mut u16,
        last_written: FileTime,
        blob_size: u32,
        blob: *mut u8,
        persist: u32,
        attribute_count: u32,
        attributes: *mut c_void,
        target_alias: *mut u16,
        user_name: *mut u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CredWriteW(credential: *const Credential, flags: u32) -> i32;
        fn CredReadW(target: *const u16, kind: u32, flags: u32, credential: *mut *mut Credential) -> i32;
        fn CredDeleteW(target: *const u16, kind: u32, flags: u32) -> i32;
        fn CredFree(buffer: *mut c_void);
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn get(name: &str) -> Option<String> {
        let target = wide(name);
        let mut c: *mut Credential = null_mut();
        // SAFETY: `target` is NUL-terminated; on success Windows returns a credential we free with CredFree.
        unsafe {
            if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut c) == 0 || c.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts((*c).blob, (*c).blob_size as usize).to_vec();
            CredFree(c as *mut c_void);
            String::from_utf8(bytes).ok()
        }
    }

    pub fn set(name: &str, value: &str) -> Result<(), String> {
        let mut target = wide(name);
        let mut user = wide("hitos");
        let mut blob = value.as_bytes().to_vec();
        let c = Credential {
            flags: 0,
            kind: CRED_TYPE_GENERIC,
            target_name: target.as_mut_ptr(),
            comment: null_mut(),
            last_written: FileTime { low: 0, high: 0 },
            blob_size: blob.len() as u32,
            blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: null_mut(),
            target_alias: null_mut(),
            user_name: user.as_mut_ptr(),
        };
        // SAFETY: every pointer refers to a live buffer of this function.
        if unsafe { CredWriteW(&c, 0) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }

    pub fn delete(name: &str) {
        let target = wide(name);
        // SAFETY: `target` is NUL-terminated.
        unsafe {
            CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0);
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::process::Command;

    pub fn get(name: &str) -> Option<String> {
        let o = Command::new("security").args(["find-generic-password", "-a", "hitos", "-s", name, "-w"]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string())
    }

    pub fn set(name: &str, value: &str) -> Result<(), String> {
        // `security` takes the secret only as an argument (or from a terminal prompt).
        let o = Command::new("security").args(["add-generic-password", "-U", "-a", "hitos", "-s", name, "-w", value]).output().map_err(|e| e.to_string())?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    }

    pub fn delete(name: &str) {
        let _ = Command::new("security").args(["delete-generic-password", "-a", "hitos", "-s", name]).output();
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use std::io::Write;
    use std::process::{Command, Stdio};

    pub fn get(name: &str) -> Option<String> {
        let o = Command::new("secret-tool").args(["lookup", "application", "hitos", "name", name]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string())
    }

    pub fn set(name: &str, value: &str) -> Result<(), String> {
        // The secret goes through stdin, never as an argument.
        let mut child = Command::new("secret-tool")
            .args(["store", "--label", name, "application", "hitos", "name", name])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        child.stdin.take().map(|mut s| s.write_all(value.as_bytes())).transpose().map_err(|e| e.to_string())?;
        let o = child.wait_with_output().map_err(|e| e.to_string())?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    }

    pub fn delete(name: &str) {
        let _ = Command::new("secret-tool").args(["clear", "application", "hitos", "name", name]).output();
    }
}

#[cfg(not(any(windows, unix)))]
mod imp {
    pub fn get(_: &str) -> Option<String> {
        None
    }
    pub fn set(_: &str, _: &str) -> Result<(), String> {
        Err("no credential store on this system".into())
    }
    pub fn delete(_: &str) {}
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn guardar_leer_y_borrar() {
        let name = format!("Hitos/test-{}", std::process::id());
        super::set(&name, "abc-123").unwrap();
        assert_eq!(super::get(&name).as_deref(), Some("abc-123"));
        super::delete(&name);
        assert!(super::get(&name).is_none());
    }
}
