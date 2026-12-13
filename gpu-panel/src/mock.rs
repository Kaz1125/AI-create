//! Fake NVAPI used only on non-Windows builds, so the UI can be launched and
//! screenshotted on a development machine without an NVIDIA GPU.

#![allow(non_snake_case)]

use crate::nvapi::*;
use std::collections::HashMap;
use std::sync::Mutex;

struct Prof {
    name: &'static str,
    exe: &'static str,
    predefined: bool,
    settings: HashMap<u32, u32>,
}

static STATE: Mutex<Vec<Prof>> = Mutex::new(Vec::new());

fn init_state() {
    let mut s = STATE.lock().unwrap();
    if !s.is_empty() {
        return;
    }
    let mut base = HashMap::new();
    base.insert(0x1057EB71, 1); // power: prefer max
    base.insert(0x10835002, 141); // FRL 141 fps
    s.push(Prof { name: "Base Profile", exe: "", predefined: true, settings: base });
    s.push(Prof { name: "Cyberpunk 2077", exe: "cyberpunk2077.exe", predefined: true, settings: HashMap::from([(0x00A879CF, 0x08416747)]) });
    s.push(Prof { name: "Counter-Strike 2", exe: "cs2.exe", predefined: true, settings: HashMap::new() });
    s.push(Prof { name: "GPU Panel - mygame", exe: "mygame.exe", predefined: false, settings: HashMap::new() });
}

fn h(i: usize) -> Handle {
    (i + 1) as Handle
}
fn idx(p: Handle) -> usize {
    p as usize - 1
}
fn put_name(dst: &mut UnicodeString, s: &str) {
    *dst = to_wide(s);
}

unsafe extern "C" fn ok0() -> NvStatus {
    NVAPI_OK
}
unsafe extern "C" fn err_msg(_: NvStatus, b: *mut ShortString) -> NvStatus {
    (&mut *b)[..4].copy_from_slice(b"mock");
    NVAPI_OK
}
unsafe extern "C" fn drv(v: *mut u32, b: *mut ShortString) -> NvStatus {
    *v = 62147;
    (&mut *b)[..13].copy_from_slice(b"r621_00-mock\0");
    NVAPI_OK
}
unsafe extern "C" fn enum_gpus(hs: *mut [Handle; 64], n: *mut u32) -> NvStatus {
    (*hs)[0] = 1 as Handle;
    *n = 1;
    NVAPI_OK
}
unsafe extern "C" fn gpu_name(_: Handle, b: *mut ShortString) -> NvStatus {
    let s = b"NVIDIA GeForce RTX 5080 (demo)\0";
    (&mut *b)[..s.len()].copy_from_slice(s);
    NVAPI_OK
}
unsafe extern "C" fn fb(_: Handle, kb: *mut u32) -> NvStatus {
    *kb = 16 * 1024 * 1024;
    NVAPI_OK
}
unsafe extern "C" fn create_session(p: *mut Handle) -> NvStatus {
    init_state();
    *p = 1 as Handle;
    NVAPI_OK
}
unsafe extern "C" fn h1(_: Handle) -> NvStatus {
    NVAPI_OK
}
unsafe extern "C" fn hfile(_: Handle, _: *const u16) -> NvStatus {
    NVAPI_OK
}
unsafe extern "C" fn create_profile(_: Handle, _: *mut NVDRS_PROFILE, out: *mut Handle) -> NvStatus {
    let mut s = STATE.lock().unwrap();
    s.push(Prof { name: "GPU Panel - new", exe: "", predefined: false, settings: HashMap::new() });
    *out = h(s.len() - 1);
    NVAPI_OK
}
unsafe extern "C" fn hh(_: Handle, _: Handle) -> NvStatus {
    NVAPI_OK
}
unsafe extern "C" fn global(_: Handle, out: *mut Handle) -> NvStatus {
    *out = h(0);
    NVAPI_OK
}
unsafe extern "C" fn prof_info(_: Handle, p: Handle, info: *mut NVDRS_PROFILE) -> NvStatus {
    let s = STATE.lock().unwrap();
    let pr = &s[idx(p)];
    put_name(&mut (*info).profileName, pr.name);
    (*info).isPredefined = pr.predefined as u32;
    (*info).numOfApps = (!pr.exe.is_empty()) as u32;
    (*info).numOfSettings = pr.settings.len() as u32;
    NVAPI_OK
}
unsafe extern "C" fn find_prof(_: Handle, _: *const u16, _: *mut Handle) -> NvStatus {
    NVAPI_PROFILE_NOT_FOUND
}
unsafe extern "C" fn enum_profiles(_: Handle, i: u32, out: *mut Handle) -> NvStatus {
    let s = STATE.lock().unwrap();
    if i as usize >= s.len() {
        return NVAPI_END_ENUMERATION;
    }
    *out = h(i as usize);
    NVAPI_OK
}
unsafe extern "C" fn create_app(_: Handle, _: Handle, _: *mut NVDRS_APPLICATION) -> NvStatus {
    NVAPI_OK
}
unsafe extern "C" fn del_app(_: Handle, _: Handle, _: *const u16) -> NvStatus {
    NVAPI_OK
}
unsafe extern "C" fn enum_apps(_: Handle, p: Handle, _: u32, n: *mut u32, a: *mut NVDRS_APPLICATION) -> NvStatus {
    let s = STATE.lock().unwrap();
    put_name(&mut (*a).appName, s[idx(p)].exe);
    *n = 1;
    NVAPI_OK
}
unsafe extern "C" fn find_app(_: Handle, _: *const u16, _: *mut Handle, _: *mut NVDRS_APPLICATION) -> NvStatus {
    NVAPI_EXECUTABLE_NOT_FOUND
}
unsafe extern "C" fn set_setting(_: Handle, p: Handle, st: *mut NVDRS_SETTING) -> NvStatus {
    let mut s = STATE.lock().unwrap();
    let cur = (*st).current;
    s[idx(p)].settings.insert((*st).settingId, cur.u32());
    NVAPI_OK
}
unsafe extern "C" fn get_setting(_: Handle, p: Handle, id: u32, st: *mut NVDRS_SETTING) -> NvStatus {
    let s = STATE.lock().unwrap();
    let (v, loc) = if let Some(v) = s[idx(p)].settings.get(&id) {
        (*v, LOCATION_CURRENT)
    } else if let Some(v) = s[0].settings.get(&id) {
        (*v, LOCATION_GLOBAL)
    } else {
        return NVAPI_SETTING_NOT_FOUND;
    };
    (*st).settingId = id;
    (*st).settingType = NVDRS_DWORD_TYPE;
    (*st).settingLocation = loc;
    let mut cur = (*st).current;
    cur.set_u32(v);
    (*st).current = cur;
    NVAPI_OK
}
unsafe extern "C" fn enum_settings(_: Handle, _: Handle, _: u32, _: *mut u32, _: *mut NVDRS_SETTING) -> NvStatus {
    NVAPI_END_ENUMERATION
}
unsafe extern "C" fn avail(_: u32, _: *mut u32, _: *mut NVDRS_SETTING_VALUES) -> NvStatus {
    NVAPI_END_ENUMERATION
}
unsafe extern "C" fn name_from_id(_: u32, _: *mut UnicodeString) -> NvStatus {
    NVAPI_SETTING_NOT_FOUND
}
unsafe extern "C" fn del_setting(_: Handle, p: Handle, id: u32) -> NvStatus {
    let mut s = STATE.lock().unwrap();
    s[idx(p)].settings.remove(&id);
    NVAPI_OK
}

pub fn api() -> Api {
    Api {
        Initialize: ok0,
        GetErrorMessage: err_msg,
        SYS_GetDriverAndBranchVersion: drv,
        EnumPhysicalGPUs: enum_gpus,
        GPU_GetFullName: gpu_name,
        GPU_GetPhysicalFrameBufferSize: fb,
        DRS_CreateSession: create_session,
        DRS_DestroySession: h1,
        DRS_LoadSettings: h1,
        DRS_SaveSettings: h1,
        DRS_LoadSettingsFromFile: hfile,
        DRS_SaveSettingsToFile: hfile,
        DRS_CreateProfile: create_profile,
        DRS_DeleteProfile: hh,
        DRS_GetCurrentGlobalProfile: global,
        DRS_GetBaseProfile: global,
        DRS_GetProfileInfo: prof_info,
        DRS_FindProfileByName: find_prof,
        DRS_EnumProfiles: enum_profiles,
        DRS_CreateApplication: create_app,
        DRS_DeleteApplication: del_app,
        DRS_EnumApplications: enum_apps,
        DRS_FindApplicationByName: find_app,
        DRS_SetSetting: set_setting,
        DRS_GetSetting: get_setting,
        DRS_EnumSettings: enum_settings,
        DRS_EnumAvailableSettingValues: avail,
        DRS_GetSettingNameFromId: name_from_id,
        DRS_DeleteProfileSetting: del_setting,
        DRS_RestoreProfileDefault: hh,
        DRS_RestoreProfileDefaultSetting: del_setting,
    }
}
