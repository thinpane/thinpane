//! What Windows encrypts, only the same user on the same computer can decrypt.

use std::{io, ptr, slice};

use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};

pub fn encrypt(data: &[u8]) -> io::Result<Vec<u8>> {
    let input = to_blob(data)?;
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: the input is only read, and both are there until it returns. The others can be null.
    let is_done = unsafe {
        CryptProtectData(
            &input,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    take(is_done, output)
}

pub fn decrypt(data: &[u8]) -> io::Result<Vec<u8>> {
    let input = to_blob(data)?;
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: as above.
    let is_done = unsafe {
        CryptUnprotectData(
            &input,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    take(is_done, output)
}

fn to_blob(data: &[u8]) -> io::Result<CRYPT_INTEGER_BLOB> {
    Ok(CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into().map_err(io::Error::other)?,
        pbData: data.as_ptr().cast_mut(),
    })
}

/// Copies what a function returned, which has to be freed.
fn take(is_done: i32, output: CRYPT_INTEGER_BLOB) -> io::Result<Vec<u8>> {
    if is_done == 0 {
        return Err(io::Error::last_os_error());
    }
    if output.pbData.is_null() {
        return Ok(Vec::new());
    }
    // SAFETY: it's as long as the function said, and nobody else has it.
    unsafe {
        let data = slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(data)
    }
}
