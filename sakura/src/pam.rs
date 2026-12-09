//! A small PAM binding: just enough to check a password (the lock screen). Links libpam directly, no
//! bindgen. Service file: /etc/pam.d/sakura (installed by the build script), falling back to "login".

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    msg: *const c_char,
}
#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    resp_retcode: c_int,
}
#[repr(C)]
struct PamConv {
    conv: extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int,
    appdata_ptr: *mut c_void,
}

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_CONV_ERR: c_int = 19;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;

#[link(name = "pam")]
extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, conv: *const PamConv, pamh: *mut *mut c_void) -> c_int;
    fn pam_authenticate(pamh: *mut c_void, flags: c_int) -> c_int;
    fn pam_acct_mgmt(pamh: *mut c_void, flags: c_int) -> c_int;
    fn pam_setcred(pamh: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(pamh: *mut c_void, status: c_int) -> c_int;
}
const PAM_REINITIALIZE_CRED: c_int = 0x0008;

extern "C" fn conv(n: c_int, msgs: *mut *const PamMessage, resp: *mut *mut PamResponse, data: *mut c_void) -> c_int {
    if n <= 0 || n > 32 {
        return PAM_CONV_ERR;
    }
    unsafe {
        let out = libc::calloc(n as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse;
        if out.is_null() {
            return PAM_BUF_ERR;
        }
        let pw = &*(data as *const CString);
        for i in 0..n as isize {
            // Linux-PAM: msgs is an array of pointers
            let m = &**msgs.offset(i);
            if m.msg_style == PAM_PROMPT_ECHO_OFF || m.msg_style == PAM_PROMPT_ECHO_ON {
                (*out.offset(i)).resp = libc::strdup(pw.as_ptr());
            }
        }
        *resp = out;
    }
    PAM_SUCCESS
}

pub fn user_name() -> String {
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if !pw.is_null() {
            return CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned();
        }
    }
    std::env::var("USER").unwrap_or_default()
}

/// True if `password` is the user's password. Blocks: run it on a thread.
pub fn check(user: &str, password: &str) -> bool {
    let service = if std::path::Path::new("/etc/pam.d/sakura").exists() { "sakura" } else { "login" };
    let (Ok(svc), Ok(u), Ok(pw)) = (CString::new(service), CString::new(user), CString::new(password)) else {
        return false;
    };
    let pw = Box::new(pw);
    let c = PamConv { conv, appdata_ptr: &*pw as *const CString as *mut c_void };
    let mut h: *mut c_void = std::ptr::null_mut();
    unsafe {
        if pam_start(svc.as_ptr(), u.as_ptr(), &c, &mut h) != PAM_SUCCESS {
            return false;
        }
        let mut r = pam_authenticate(h, 0);
        if r == PAM_SUCCESS {
            r = pam_acct_mgmt(h, 0);
            // an expired account still unlocks its own session
            if r != PAM_SUCCESS {
                tracing::warn!("pam account check: {r} — unlocking anyway");
                r = PAM_SUCCESS;
            }
            let _ = pam_setcred(h, PAM_REINITIALIZE_CRED);
        }
        pam_end(h, r);
        r == PAM_SUCCESS
    }
}

#[cfg(test)]
mod tests {
    /// Needs a user `sktest` with password `sakura-pw` and root (to read the shadow file):
    ///   useradd sktest && echo sktest:sakura-pw | chpasswd && cargo test -- --ignored
    #[test]
    #[ignore]
    fn pam_checks_a_real_password() {
        assert!(super::check("sktest", "sakura-pw"));
        assert!(!super::check("sktest", "wrong"));
    }
}
