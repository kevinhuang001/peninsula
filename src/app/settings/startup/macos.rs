use super::Status;
use objc2::{
    msg_send, msg_send_id,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Bool},
};
use objc2_foundation::{NSBundle, NSError};
use std::sync::OnceLock;

fn service_class() -> Option<&'static AnyClass> {
    static CLASS: OnceLock<Option<&'static AnyClass>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        // Load at runtime so macOS 12 still starts without SMAppService.
        // The framework remains loaded for the lifetime of the process.
        unsafe {
            libc::dlopen(
                c"/System/Library/Frameworks/ServiceManagement.framework/ServiceManagement"
                    .as_ptr(),
                libc::RTLD_LAZY | libc::RTLD_LOCAL,
            );
        }
        AnyClass::get("SMAppService")
    })
}

fn service() -> Result<Retained<AnyObject>, &'static str> {
    let class = service_class().ok_or("开机自启需要 macOS 13 或更新版本。")?;
    if unsafe { NSBundle::mainBundle().bundleIdentifier() }.is_none() {
        return Err("请从已安装的灵动岛.app 打开应用后设置自启。");
    }
    let service: Option<Retained<AnyObject>> = unsafe { msg_send_id![class, mainApp] };
    service.ok_or("系统找不到灵动岛的登录项。")
}

pub(super) fn status() -> Result<Status, String> {
    let service = match service() {
        Ok(service) => service,
        Err(reason) => return Ok(Status::Unavailable(reason)),
    };
    let value: isize = unsafe { msg_send![&*service, status] };
    Ok(match value {
        0 => Status::Disabled,
        1 => Status::Enabled,
        2 => Status::RequiresApproval,
        _ => Status::Unavailable("系统找不到灵动岛的登录项。"),
    })
}

pub(super) fn set_enabled(enabled: bool) -> Result<(), String> {
    let service = service()?;
    let mut error: Option<Retained<NSError>> = None;
    let changed: Bool = unsafe {
        if enabled {
            msg_send![&*service, registerAndReturnError: &mut error]
        } else {
            msg_send![&*service, unregisterAndReturnError: &mut error]
        }
    };
    if changed.as_bool()
        || matches!(
            (enabled, status()?),
            (true, Status::Enabled | Status::RequiresApproval) | (false, Status::Disabled)
        )
    {
        return Ok(());
    }
    Err(error.map_or_else(
        || "系统拒绝更改登录项。".into(),
        |error| error.localizedDescription().to_string(),
    ))
}

pub(super) fn open_settings() {
    if let Some(class) = service_class() {
        let _: () = unsafe { msg_send![class, openSystemSettingsLoginItems] };
    }
}
