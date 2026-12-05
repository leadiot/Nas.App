//! 授权令牌的本地加密：Windows 用 DPAPI 绑定当前用户，其他系统暂不落密文。

use crate::error::{AppError, AppResult};

/// 密文文件前缀，用来区分新格式与历史明文。
pub const PREFIX: &str = "NASSEC1:";

/// 应用级熵值：同用户下的其他程序不知道这段内容，就无法直接调用 DPAPI 解密。
#[cfg(windows)]
const ENTROPY: &[u8] = b"Nas.Net session secret";

/// 加密数据；当前平台不支持加密时返回 `None`，调用方按明文保存。
#[cfg(windows)]
pub fn protect(data: &[u8]) -> AppResult<Option<Vec<u8>>> {
    dpapi(data, true).map(Some)
}

/// 解密数据。
#[cfg(windows)]
pub fn unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    dpapi(data, false)
}

#[cfg(not(windows))]
pub fn protect(_data: &[u8]) -> AppResult<Option<Vec<u8>>> {
    Ok(None)
}

#[cfg(not(windows))]
pub fn unprotect(_data: &[u8]) -> AppResult<Vec<u8>> {
    Err(AppError::Api("当前系统不支持解密授权文件".to_string()))
}

/// DPAPI 加解密，内存由 crypt32 分配，取出后立即归还。
#[cfg(windows)]
fn dpapi(data: &[u8], encrypt: bool) -> AppResult<Vec<u8>> {
    use windows::Win32::Security::Cryptography::{
        CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB, CryptMemFree, CryptProtectData,
        CryptUnprotectData,
    };
    use windows::core::PCWSTR;

    let mut plain = data.to_vec();
    let mut entropy = ENTROPY.to_vec();
    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_mut_ptr(),
    };
    let entropy = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();

    let result = unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                Some(&entropy),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                None,
                Some(&entropy),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if result.is_err() {
        let message = if encrypt {
            "令牌本地加密失败"
        } else {
            "令牌本地解密失败，需要重新绑定设备"
        };
        return Err(AppError::Api(message.to_string()));
    }

    let bytes = if output.pbData.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() }
    };
    if !output.pbData.is_null() {
        unsafe { CryptMemFree(Some(output.pbData as *const core::ffi::c_void)) };
    }

    Ok(bytes)
}
