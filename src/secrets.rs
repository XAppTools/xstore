//! Protect the Windows user’s Apple session and signing key with DPAPI.
use std::io;
#[cfg(windows)]
fn transform(data: &[u8], protect: bool) -> io::Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let input = CRYPT_INTEGER_BLOB {
        cbData: data
            .len()
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidInput)?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI reads the live input slice and allocates its own output.
    // Copy that result before returning ownership to LocalFree exactly once.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let bytes = if output.cbData == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
        };
        LocalFree(output.pbData.cast());
        Ok(bytes)
    }
}

pub fn encode(data: &[u8]) -> io::Result<Vec<u8>> {
    #[cfg(windows)]
    {
        transform(data, true)
    }
    #[cfg(not(windows))]
    {
        Ok(data.to_vec())
    }
}
pub fn decode(data: &[u8]) -> io::Result<Vec<u8>> {
    #[cfg(windows)]
    {
        transform(data, false)
    }
    #[cfg(not(windows))]
    {
        Ok(data.to_vec())
    }
}

#[cfg(all(test, windows))]
#[test]
fn user_protection_round_trip_and_tamper() {
    let mut blob = encode(b"sample").unwrap();
    assert_ne!(blob, b"sample");
    assert_eq!(decode(&blob).unwrap(), b"sample");
    blob.truncate(blob.len() / 2);
    assert!(decode(&blob).is_err());
}
