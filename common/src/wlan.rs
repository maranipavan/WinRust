//! Windows Server can omit the Wireless LAN feature, including its DLL.
#![allow(non_snake_case)]
use core::ffi::c_void;
use std::sync::OnceLock;
use windows_sys::{
    core::{BOOL, GUID, PCWSTR},
    Win32::{Foundation::{ERROR_PROC_NOT_FOUND, FARPROC, HANDLE, HMODULE}, NetworkManagement::WiFi::*, System::LibraryLoader::*},
};

fn symbol(name: &'static [u8]) -> FARPROC {
    // Retain the system DLL for the lifetime of registered callbacks.
    static MODULE: OnceLock<usize> = OnceLock::new();
    let module = *MODULE.get_or_init(|| unsafe {
        LoadLibraryExW(windows_sys::core::w!("wlanapi.dll"), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) as usize
    });
    if module == 0 { return None }
    unsafe { GetProcAddress(module as HMODULE, name.as_ptr()) }
}

// Each declaration mirrors the same export in windows-sys. Missing exports follow
// the failure paths already used when the WLAN service is stopped.
macro_rules! optional_wlan {
    ($name:ident($($arg:ident: $ty:ty),*) -> $ret:ty, $missing:expr) => {
        pub unsafe fn $name($($arg: $ty),*) -> $ret {
            type Entry = unsafe extern "system" fn($($ty),*) -> $ret;
            static ENTRY: OnceLock<Option<Entry>> = OnceLock::new();
            let entry = ENTRY.get_or_init(|| symbol(concat!(stringify!($name), "\0").as_bytes())
                .map(|p| unsafe { core::mem::transmute::<_, Entry>(p) }));
            match entry {
                Some(f) => unsafe { f($($arg),*) },
                None => $missing,
            }
        }
    };
}

optional_wlan!(WlanCloseHandle(hclienthandle: HANDLE, preserved: *const c_void) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanConnect(hclienthandle: HANDLE, pinterfaceguid: *const GUID, pconnectionparameters: *const WLAN_CONNECTION_PARAMETERS, preserved: *const c_void) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanDeleteProfile(hclienthandle: HANDLE, pinterfaceguid: *const GUID, strprofilename: PCWSTR, preserved: *const c_void) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanDisconnect(hclienthandle: HANDLE, pinterfaceguid: *const GUID, preserved: *const c_void) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanEnumInterfaces(hclienthandle: HANDLE, preserved: *const c_void, ppinterfacelist: *mut *mut WLAN_INTERFACE_INFO_LIST) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanFreeMemory(pmemory: *const c_void) -> (), ());

optional_wlan!(WlanGetAvailableNetworkList(hclienthandle: HANDLE, pinterfaceguid: *const GUID, dwflags: u32, preserved: *const c_void, ppavailablenetworklist: *mut *mut WLAN_AVAILABLE_NETWORK_LIST) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanOpenHandle(dwclientversion: u32, preserved: *const c_void, pdwnegotiatedversion: *mut u32, phclienthandle: *mut HANDLE) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanQueryInterface(hclienthandle: HANDLE, pinterfaceguid: *const GUID, opcode: WLAN_INTF_OPCODE, preserved: *const c_void, pdwdatasize: *mut u32, ppdata: *mut *mut c_void, pwlanopcodevaluetype: *mut WLAN_OPCODE_VALUE_TYPE) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanReasonCodeToString(dwreasoncode: u32, dwbuffersize: u32, pstringbuffer: PCWSTR, preserved: *const c_void) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanRegisterNotification(hclienthandle: HANDLE, dwnotifsource: WLAN_NOTIFICATION_SOURCES, bignoreduplicate: BOOL, funccallback: WLAN_NOTIFICATION_CALLBACK, pcallbackcontext: *const c_void, preserved: *const c_void, pdwprevnotifsource: *mut u32) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanScan(hclienthandle: HANDLE, pinterfaceguid: *const GUID, pdot11ssid: *const DOT11_SSID, piedata: *const WLAN_RAW_DATA, preserved: *const c_void) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanSetInterface(hclienthandle: HANDLE, pinterfaceguid: *const GUID, opcode: WLAN_INTF_OPCODE, dwdatasize: u32, pdata: *const c_void, preserved: *const c_void) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanSetProfile(hclienthandle: HANDLE, pinterfaceguid: *const GUID, dwflags: u32, strprofilexml: PCWSTR, stralluserprofilesecurity: PCWSTR, boverwrite: BOOL, preserved: *const c_void, pdwreasoncode: *mut u32) -> u32, ERROR_PROC_NOT_FOUND);

optional_wlan!(WlanSetProfileEapXmlUserData(hclienthandle: HANDLE, pinterfaceguid: *const GUID, strprofilename: PCWSTR, dwflags: WLAN_SET_EAPHOST_FLAGS, streapxmluserdata: PCWSTR, preserved: *const c_void) -> u32, ERROR_PROC_NOT_FOUND);
