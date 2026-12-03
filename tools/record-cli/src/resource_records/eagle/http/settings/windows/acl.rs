//! The companion uses ordinary access-allowed ACEs for the current user and SYSTEM only.

use std::{
    ffi::c_void,
    fs::File,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL,
        Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
        CreateWellKnownSid, DACL_SECURITY_INFORMATION, EqualSid, GetAce,
        GetSecurityDescriptorControl, GetTokenInformation, IsValidAcl, IsValidSid,
        OWNER_SECURITY_INFORMATION, PSID, SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER, TokenUser,
        WinLocalSystemSid,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

const ERROR: &str = "original settings owner or ACL is not private to this user and SYSTEM";
const ACCESS_ALLOWED: u8 = 0;
// .NET FileSystemRights.FullControl as emitted by the companion settings writer.
const FULL_CONTROL: u32 = 0x001f_01ff;

pub(super) fn check(file: &File) -> Result<(), String> {
    let user = current_user()?;
    let mut system = [0u32; 17]; // SECURITY_MAX_SID_SIZE bytes, DWORD aligned.
    let system_sid = system.as_mut_ptr().cast();
    let mut length = size_of_val(&system) as u32;
    // SAFETY: the output buffer is aligned and large enough for a Windows SID.
    if unsafe { CreateWellKnownSid(WinLocalSystemSid, null_mut(), system_sid, &mut length) } == 0 {
        return Err(ERROR.into());
    }
    let (descriptor, owner, dacl) = read_security(file)?;
    // SAFETY: the descriptor owns both validated pointers. Keep it alive through the ACE checks.
    let valid = unsafe {
        let sid = (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        EqualSid(owner, sid) != 0 && private_acl(dacl, sid, system_sid)
    };
    drop(descriptor);
    if !valid {
        return Err(ERROR.into());
    }
    Ok(())
}

fn read_security(file: &File) -> Result<(Descriptor, PSID, *mut ACL), String> {
    let mut owner = null_mut();
    let mut dacl = null_mut();
    let mut descriptor = Descriptor(null_mut());
    let (mut control, mut revision) = (0, 0);
    // SAFETY: all out-pointers address stack storage; the file handle is live.
    // The SID and ACL returned by GetSecurityInfo borrow its owned descriptor.
    unsafe {
        if GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor.0,
        ) != 0
            || owner.is_null()
            || IsValidSid(owner) == 0
            || dacl.is_null()
            || IsValidAcl(dacl) == 0
            || GetSecurityDescriptorControl(descriptor.0, &mut control, &mut revision) == 0
            || control & SE_DACL_PROTECTED == 0
        {
            return Err(ERROR.into());
        }
    }
    Ok((descriptor, owner, dacl))
}

unsafe fn private_acl(acl: *mut ACL, user: PSID, system: PSID) -> bool {
    // SAFETY: caller validated the API-owned ACL and keeps its descriptor live.
    // GetAce gives a pointer into that ACL. Validate content before reading its SID.
    unsafe {
        let expected: &[PSID] = if EqualSid(user, system) != 0 {
            &[user]
        } else {
            &[user, system]
        };
        let count = (*acl).AceCount;
        usize::from(count) == expected.len()
            && expected.iter().all(|principal| {
                (0..u32::from(count)).any(|index| {
                    full_control_principal(acl, index)
                        .is_some_and(|sid| EqualSid(sid, *principal) != 0)
                })
            })
    }
}

// SAFETY: acl must be valid and kept alive by the caller.
unsafe fn full_control_principal(acl: *mut ACL, index: u32) -> Option<PSID> {
    unsafe {
        let mut entry = null_mut();
        if GetAce(acl, index, &mut entry) == 0 || entry.is_null() {
            return None;
        }
        let header = &*entry.cast::<ACE_HEADER>();
        if header.AceType != ACCESS_ALLOWED
            || header.AceFlags != 0
            || usize::from(header.AceSize) < 16
        {
            return None;
        }
        let ace = entry.cast::<ACCESS_ALLOWED_ACE>();
        let sid = (&raw mut (*ace).SidStart).cast::<c_void>();
        let sid_subauthorities = *sid.cast::<u8>().add(1);
        (16 + 4 * usize::from(sid_subauthorities) == usize::from(header.AceSize)
            && (*ace).Mask == FULL_CONTROL
            && IsValidSid(sid) != 0)
            .then_some(sid)
    }
}

fn current_user() -> Result<Vec<usize>, String> {
    let mut token = null_mut();
    let mut length = 0;
    // SAFETY: this obtains an owned process token and selects a correctly aligned buffer.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(ERROR.into());
        }
        let token = OwnedHandle::from_raw_handle(token);
        GetTokenInformation(token.as_raw_handle(), TokenUser, null_mut(), 0, &mut length);
        if length < size_of::<TOKEN_USER>() as u32 || length > 4096 {
            return Err(ERROR.into());
        }
        let mut user = vec![0usize; (length as usize).div_ceil(size_of::<usize>())];
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            user.as_mut_ptr().cast(),
            length,
            &mut length,
        ) == 0
        {
            return Err(ERROR.into());
        }
        Ok(user)
    }
}

struct Descriptor(*mut c_void);

impl Drop for Descriptor {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: GetSecurityInfo allocated this descriptor with LocalAlloc.
            unsafe { LocalFree(self.0) };
        }
    }
}
