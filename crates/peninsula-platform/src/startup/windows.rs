use super::Status;
use std::{io, os::windows::ffi::OsStrExt};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR},
        System::Registry::{
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
            RRF_RT_REG_SZ,
        },
    },
};

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const VALUE: PCWSTR = w!("Peninsula.IslandLab");

pub(super) fn status() -> Result<Status, String> {
    let mut size = 0;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            VALUE,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    match result {
        ERROR_SUCCESS => Ok(Status::Enabled),
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(Status::Disabled),
        result => Err(os_error(result)),
    }
}

pub(super) fn set_enabled(enabled: bool) -> Result<(), String> {
    let result = if enabled {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let command: Vec<u16> = std::iter::once(u16::from(b'"'))
            .chain(executable.as_os_str().encode_wide())
            .chain([u16::from(b'"'), 0])
            .collect();
        if command.len() > 261 {
            return Err("应用路径过长，无法写入 Windows 自启项".into());
        }
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                VALUE,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                std::mem::size_of_val(command.as_slice()) as u32,
            )
        }
    } else {
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE) } {
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => ERROR_SUCCESS,
            result => result,
        }
    };
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(os_error(result))
    }
}

fn os_error(result: WIN32_ERROR) -> String {
    io::Error::from_raw_os_error(result.0 as i32).to_string()
}
