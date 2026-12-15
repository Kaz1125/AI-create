//! Minimal runtime binding to NVIDIA's NVAPI (nvapi64.dll, shipped with the driver).
//!
//! Functions are resolved through `nvapi_QueryInterface` with the IDs published in
//! NVIDIA's MIT-licensed `nvapi_interface.h` (https://github.com/NVIDIA/nvapi).
//! Struct layouts follow `nvapi.h` (`#pragma pack(4)`), sizes were checked against the
//! C header with a compiler: NVDRS_SETTING_V1 = 12320, NVDRS_SETTING_VALUES = 414112,
//! NVDRS_PROFILE_V1 = 4116, NVDRS_APPLICATION_V4 = 20492 bytes.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;

pub type NvStatus = i32;
pub type Handle = *mut c_void;

pub const NVAPI_OK: NvStatus = 0;
pub const NVAPI_END_ENUMERATION: NvStatus = -7;
pub const NVAPI_INVALID_USER_PRIVILEGE: NvStatus = -137;
pub const NVAPI_SETTING_NOT_FOUND: NvStatus = -160;
pub const NVAPI_PROFILE_NOT_FOUND: NvStatus = -163;
pub const NVAPI_EXECUTABLE_NOT_FOUND: NvStatus = -166;

pub const UNICODE_MAX: usize = 2048;
pub const BINARY_MAX: usize = 4096;
pub const SETTING_MAX_VALUES: usize = 100;

pub type UnicodeString = [u16; UNICODE_MAX];
pub type ShortString = [u8; 64];

/// Union of DWORD / binary / wide string / QWORD / float, as in nvapi.h (4100 bytes).
#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct SettingUnion {
    pub raw: [u8; 4 + BINARY_MAX],
}

impl SettingUnion {
    pub fn u32(&self) -> u32 {
        u32::from_le_bytes([self.raw[0], self.raw[1], self.raw[2], self.raw[3]])
    }
    pub fn set_u32(&mut self, v: u32) {
        self.raw[..4].copy_from_slice(&v.to_le_bytes());
    }
    pub fn wstr(&self) -> String {
        let words: Vec<u16> = self.raw[..UNICODE_MAX * 2]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&w| w != 0)
            .collect();
        String::from_utf16_lossy(&words)
    }
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct NVDRS_SETTING {
    pub version: u32,
    pub settingName: UnicodeString,
    pub settingId: u32,
    pub settingType: u32,
    pub settingLocation: u32,
    pub isCurrentPredefined: u32,
    pub isPredefinedValid: u32,
    pub predefined: SettingUnion,
    pub current: SettingUnion,
}

#[repr(C, packed(4))]
pub struct NVDRS_SETTING_VALUES {
    pub version: u32,
    pub numSettingValues: u32,
    pub settingType: u32,
    pub default: SettingUnion,
    pub values: [SettingUnion; SETTING_MAX_VALUES],
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct NVDRS_PROFILE {
    pub version: u32,
    pub profileName: UnicodeString,
    pub gpuSupport: u32,
    pub isPredefined: u32,
    pub numOfApps: u32,
    pub numOfSettings: u32,
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct NVDRS_APPLICATION {
    pub version: u32,
    pub isPredefined: u32,
    pub appName: UnicodeString,
    pub userFriendlyName: UnicodeString,
    pub launcher: UnicodeString,
    pub fileInFolder: UnicodeString,
    pub flags: u32,
    pub commandLine: UnicodeString,
}

const _: () = assert!(std::mem::size_of::<NVDRS_SETTING>() == 12320);
const _: () = assert!(std::mem::size_of::<NVDRS_SETTING_VALUES>() == 414112);
const _: () = assert!(std::mem::size_of::<NVDRS_PROFILE>() == 4116);
const _: () = assert!(std::mem::size_of::<NVDRS_APPLICATION>() == 20492);

const fn ver<T>(v: u32) -> u32 {
    std::mem::size_of::<T>() as u32 | (v << 16)
}
pub const NVDRS_SETTING_VER: u32 = ver::<NVDRS_SETTING>(1);
pub const NVDRS_SETTING_VALUES_VER: u32 = ver::<NVDRS_SETTING_VALUES>(1);
pub const NVDRS_PROFILE_VER: u32 = ver::<NVDRS_PROFILE>(1);
pub const NVDRS_APPLICATION_VER: u32 = ver::<NVDRS_APPLICATION>(4);

pub const NVDRS_DWORD_TYPE: u32 = 0;
pub const NVDRS_WSTRING_TYPE: u32 = 3;

pub const LOCATION_CURRENT: u32 = 0;
pub const LOCATION_GLOBAL: u32 = 1;
pub const LOCATION_BASE: u32 = 2;
pub const LOCATION_DEFAULT: u32 = 3;

pub fn to_wide(s: &str) -> UnicodeString {
    let mut out = [0u16; UNICODE_MAX];
    for (i, w) in s.encode_utf16().take(UNICODE_MAX - 1).enumerate() {
        out[i] = w;
    }
    out
}

pub fn from_wide(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

/// Zero-initialised heap allocation for the large NVAPI structs.
pub fn boxed_zeroed<T>() -> Box<T> {
    unsafe {
        let layout = std::alloc::Layout::new::<T>();
        let p = std::alloc::alloc_zeroed(layout) as *mut T;
        if p.is_null() {
            std::alloc::handle_alloc_error(layout);
        }
        Box::from_raw(p)
    }
}

macro_rules! nvapi_fns {
    ($( $field:ident = $id:literal : fn($($arg:ty),*); )*) => {
        pub struct Api {
            $( pub $field: unsafe extern "C" fn($($arg),*) -> NvStatus, )*
        }
        impl Api {
            unsafe fn resolve(q: QueryInterface) -> Result<Self, String> {
                Ok(Self {
                    $( $field: {
                        let p = q($id);
                        if p.is_null() {
                            return Err(format!("NVAPI 関数 {} が見つかりません", stringify!($field)));
                        }
                        std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($arg),*) -> NvStatus>(p)
                    }, )*
                })
            }
        }
    };
}

type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;

nvapi_fns! {
    Initialize = 0x0150e828: fn();
    GetErrorMessage = 0x6c2d048c: fn(NvStatus, *mut ShortString);
    SYS_GetDriverAndBranchVersion = 0x2926aaad: fn(*mut u32, *mut ShortString);
    EnumPhysicalGPUs = 0xe5ac921f: fn(*mut [Handle; 64], *mut u32);
    GPU_GetFullName = 0xceee8e9f: fn(Handle, *mut ShortString);
    GPU_GetPhysicalFrameBufferSize = 0x46fbeb03: fn(Handle, *mut u32);
    DRS_CreateSession = 0x0694d52e: fn(*mut Handle);
    DRS_DestroySession = 0xdad9cff8: fn(Handle);
    DRS_LoadSettings = 0x375dbd6b: fn(Handle);
    DRS_SaveSettings = 0xfcbc7e14: fn(Handle);
    DRS_LoadSettingsFromFile = 0xd3ede889: fn(Handle, *const u16);
    DRS_SaveSettingsToFile = 0x2be25df8: fn(Handle, *const u16);
    DRS_CreateProfile = 0xcc176068: fn(Handle, *mut NVDRS_PROFILE, *mut Handle);
    DRS_DeleteProfile = 0x17093206: fn(Handle, Handle);
    DRS_GetCurrentGlobalProfile = 0x617bff9f: fn(Handle, *mut Handle);
    DRS_GetBaseProfile = 0xda8466a0: fn(Handle, *mut Handle);
    DRS_GetProfileInfo = 0x61cd6fd6: fn(Handle, Handle, *mut NVDRS_PROFILE);
    DRS_FindProfileByName = 0x7e4a9a0b: fn(Handle, *const u16, *mut Handle);
    DRS_EnumProfiles = 0xbc371ee0: fn(Handle, u32, *mut Handle);
    DRS_CreateApplication = 0x4347a9de: fn(Handle, Handle, *mut NVDRS_APPLICATION);
    DRS_DeleteApplication = 0x2c694bc6: fn(Handle, Handle, *const u16);
    DRS_EnumApplications = 0x7fa2173a: fn(Handle, Handle, u32, *mut u32, *mut NVDRS_APPLICATION);
    DRS_FindApplicationByName = 0xeee566b2: fn(Handle, *const u16, *mut Handle, *mut NVDRS_APPLICATION);
    DRS_SetSetting = 0x577dd202: fn(Handle, Handle, *mut NVDRS_SETTING);
    DRS_GetSetting = 0x73bf8338: fn(Handle, Handle, u32, *mut NVDRS_SETTING);
    DRS_EnumSettings = 0xae3039da: fn(Handle, Handle, u32, *mut u32, *mut NVDRS_SETTING);
    DRS_EnumAvailableSettingValues = 0x2ec39f90: fn(u32, *mut u32, *mut NVDRS_SETTING_VALUES);
    DRS_GetSettingNameFromId = 0xd61cbe6e: fn(u32, *mut UnicodeString);
    DRS_DeleteProfileSetting = 0xe4a26362: fn(Handle, Handle, u32);
    DRS_RestoreProfileDefault = 0xfa5f6134: fn(Handle, Handle);
    DRS_RestoreProfileDefaultSetting = 0x53f0381e: fn(Handle, Handle, u32);
}

impl Api {
    pub fn error_text(&self, st: NvStatus) -> String {
        let mut buf: ShortString = [0; 64];
        unsafe { (self.GetErrorMessage)(st, &mut buf) };
        let end = buf.iter().position(|&c| c == 0).unwrap_or(64);
        let msg = String::from_utf8_lossy(&buf[..end]).to_string();
        if msg.is_empty() { format!("NVAPI エラー {st}") } else { format!("{msg} ({st})") }
    }
}

#[cfg(windows)]
pub fn load() -> Result<&'static Api, String> {
    use std::sync::OnceLock;
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        let name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
        let module = LoadLibraryW(name.as_ptr());
        if module.is_null() {
            return Err("nvapi64.dll を読み込めません。NVIDIA ドライバが入っていない可能性があります。".into());
        }
        let q = GetProcAddress(module, b"nvapi_QueryInterface\0".as_ptr())
            .ok_or_else(|| "nvapi_QueryInterface が見つかりません".to_string())?;
        let q: QueryInterface = std::mem::transmute(q);
        let api = Api::resolve(q)?;
        let st = (api.Initialize)();
        if st != NVAPI_OK {
            return Err(format!("NVAPI の初期化に失敗しました: {}", api.error_text(st)));
        }
        Ok(api)
    })
    .as_ref()
    .map_err(|e| e.clone())
}

/// Non-Windows builds use a fake driver so the UI can be previewed without a GPU.
#[cfg(not(windows))]
pub fn load() -> Result<&'static Api, String> {
    use std::sync::OnceLock;
    static API: OnceLock<Api> = OnceLock::new();
    Ok(API.get_or_init(crate::mock::api))
}
