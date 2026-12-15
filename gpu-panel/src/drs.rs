//! Safe-ish wrapper over the NVAPI Driver Settings (DRS) API: the same settings store
//! the old NVIDIA Control Panel "Manage 3D settings" page reads and writes.

use crate::nvapi::{self, Api, Handle, NvStatus};
use std::collections::HashMap;
use std::path::Path;

pub struct Session {
    api: &'static Api,
    h: Handle,
}

#[derive(Clone, Debug)]
pub struct ProfileInfo {
    pub handle: Handle,
    pub name: String,
    pub predefined: bool,
    pub apps: Vec<AppInfo>,
}

#[derive(Clone, Debug)]
pub struct AppInfo {
    pub exe: String,
    #[allow(dead_code)]
    pub friendly: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Set on this profile by the user.
    ThisProfileUser,
    /// Predefined by NVIDIA on this profile.
    ThisProfilePredefined,
    /// Inherited from the global / base profile.
    Global,
    /// Driver default.
    Default,
}

#[derive(Clone, Debug)]
pub struct SettingValue {
    pub id: u32,
    pub is_dword: bool,
    pub value: u32,
    pub text: Option<String>,
    pub source: Source,
}

pub type Result<T> = std::result::Result<T, String>;

unsafe impl Send for Session {}

impl Session {
    pub fn open() -> Result<Self> {
        let api = nvapi::load()?;
        let mut h: Handle = std::ptr::null_mut();
        let s = Self::check(api, unsafe { (api.DRS_CreateSession)(&mut h) })
            .map(|_| Self { api, h })?;
        s.reload()?;
        Ok(s)
    }

    fn check(api: &Api, st: NvStatus) -> Result<()> {
        if st == nvapi::NVAPI_OK {
            Ok(())
        } else if st == nvapi::NVAPI_INVALID_USER_PRIVILEGE {
            Err("管理者権限が必要です。「管理者として再起動」を押してください。".into())
        } else {
            Err(api.error_text(st))
        }
    }

    fn ok(&self, st: NvStatus) -> Result<()> {
        Self::check(self.api, st)
    }

    pub fn reload(&self) -> Result<()> {
        self.ok(unsafe { (self.api.DRS_LoadSettings)(self.h) })
    }

    pub fn save(&self) -> Result<()> {
        self.ok(unsafe { (self.api.DRS_SaveSettings)(self.h) })
    }

    pub fn global_profile(&self) -> Result<Handle> {
        let mut p: Handle = std::ptr::null_mut();
        self.ok(unsafe { (self.api.DRS_GetCurrentGlobalProfile)(self.h, &mut p) })?;
        Ok(p)
    }

    pub fn profile_name(&self, p: Handle) -> Result<String> {
        let mut info = nvapi::boxed_zeroed::<nvapi::NVDRS_PROFILE>();
        info.version = nvapi::NVDRS_PROFILE_VER;
        self.ok(unsafe { (self.api.DRS_GetProfileInfo)(self.h, p, &mut *info) })?;
        let name = info.profileName;
        Ok(nvapi::from_wide(&name))
    }

    /// Lists every profile that has at least one application attached.
    pub fn profiles_with_apps(&self) -> Result<Vec<ProfileInfo>> {
        let mut out = Vec::new();
        let mut info = nvapi::boxed_zeroed::<nvapi::NVDRS_PROFILE>();
        let mut i = 0u32;
        loop {
            let mut p: Handle = std::ptr::null_mut();
            let st = unsafe { (self.api.DRS_EnumProfiles)(self.h, i, &mut p) };
            if st == nvapi::NVAPI_END_ENUMERATION {
                break;
            }
            self.ok(st)?;
            i += 1;
            info.version = nvapi::NVDRS_PROFILE_VER;
            if unsafe { (self.api.DRS_GetProfileInfo)(self.h, p, &mut *info) } != nvapi::NVAPI_OK {
                continue;
            }
            if info.numOfApps == 0 {
                continue;
            }
            let name = info.profileName;
            let apps = self.apps_of(p, info.numOfApps).unwrap_or_default();
            out.push(ProfileInfo {
                handle: p,
                name: nvapi::from_wide(&name),
                predefined: info.isPredefined != 0,
                apps,
            });
        }
        Ok(out)
    }

    fn apps_of(&self, p: Handle, n: u32) -> Result<Vec<AppInfo>> {
        let mut buf: Vec<nvapi::NVDRS_APPLICATION> = Vec::with_capacity(n as usize);
        unsafe {
            std::ptr::write_bytes(buf.as_mut_ptr(), 0, n as usize);
            buf.set_len(n as usize);
        }
        for a in buf.iter_mut() {
            a.version = nvapi::NVDRS_APPLICATION_VER;
        }
        let mut count = n;
        self.ok(unsafe { (self.api.DRS_EnumApplications)(self.h, p, 0, &mut count, buf.as_mut_ptr()) })?;
        Ok(buf[..count as usize]
            .iter()
            .map(|a| {
                let exe = a.appName;
                let fr = a.userFriendlyName;
                AppInfo { exe: nvapi::from_wide(&exe), friendly: nvapi::from_wide(&fr) }
            })
            .collect())
    }

    /// Finds the profile an executable belongs to, creating a user profile when none exists.
    pub fn profile_for_exe(&self, exe_path: &Path) -> Result<Handle> {
        let exe = exe_path
            .file_name()
            .map(|f| f.to_string_lossy().to_lowercase())
            .ok_or("ファイル名が不正です")?;
        let wexe = nvapi::to_wide(&exe);
        let mut p: Handle = std::ptr::null_mut();
        let mut app = nvapi::boxed_zeroed::<nvapi::NVDRS_APPLICATION>();
        app.version = nvapi::NVDRS_APPLICATION_VER;
        let st = unsafe { (self.api.DRS_FindApplicationByName)(self.h, wexe.as_ptr(), &mut p, &mut *app) };
        if st == nvapi::NVAPI_OK && !p.is_null() {
            return Ok(p);
        }
        let stem = exe_path
            .file_stem()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_else(|| exe.clone());
        let mut prof = nvapi::boxed_zeroed::<nvapi::NVDRS_PROFILE>();
        prof.version = nvapi::NVDRS_PROFILE_VER;
        prof.profileName = nvapi::to_wide(&format!("GPU Panel - {stem}"));
        let mut newp: Handle = std::ptr::null_mut();
        self.ok(unsafe { (self.api.DRS_CreateProfile)(self.h, &mut *prof, &mut newp) })?;
        let mut app = nvapi::boxed_zeroed::<nvapi::NVDRS_APPLICATION>();
        app.version = nvapi::NVDRS_APPLICATION_VER;
        app.appName = wexe;
        app.userFriendlyName = nvapi::to_wide(&stem);
        self.ok(unsafe { (self.api.DRS_CreateApplication)(self.h, newp, &mut *app) })?;
        self.save()?;
        Ok(newp)
    }

    pub fn get(&self, p: Handle, id: u32) -> Result<Option<SettingValue>> {
        let mut s = nvapi::boxed_zeroed::<nvapi::NVDRS_SETTING>();
        s.version = nvapi::NVDRS_SETTING_VER;
        let st = unsafe { (self.api.DRS_GetSetting)(self.h, p, id, &mut *s) };
        if st == nvapi::NVAPI_SETTING_NOT_FOUND {
            return Ok(None);
        }
        self.ok(st)?;
        Ok(Some(Self::to_value(&s)))
    }

    fn to_value(s: &nvapi::NVDRS_SETTING) -> SettingValue {
        let source = match s.settingLocation {
            nvapi::LOCATION_CURRENT if s.isCurrentPredefined != 0 => Source::ThisProfilePredefined,
            nvapi::LOCATION_CURRENT => Source::ThisProfileUser,
            nvapi::LOCATION_GLOBAL | nvapi::LOCATION_BASE => Source::Global,
            _ => Source::Default,
        };
        let ty = s.settingType;
        let cur = s.current;
        SettingValue {
            id: s.settingId,
            is_dword: ty == nvapi::NVDRS_DWORD_TYPE,
            value: cur.u32(),
            text: (ty == nvapi::NVDRS_WSTRING_TYPE).then(|| cur.wstr()),
            source,
        }
    }

    /// All settings explicitly stored on a profile (user or predefined).
    pub fn settings_of(&self, p: Handle) -> Result<HashMap<u32, SettingValue>> {
        const CHUNK: u32 = 64;
        let mut out = HashMap::new();
        let mut buf: Vec<nvapi::NVDRS_SETTING> = Vec::with_capacity(CHUNK as usize);
        unsafe {
            std::ptr::write_bytes(buf.as_mut_ptr(), 0, CHUNK as usize);
            buf.set_len(CHUNK as usize);
        }
        let mut start = 0u32;
        loop {
            for s in buf.iter_mut() {
                s.version = nvapi::NVDRS_SETTING_VER;
            }
            let mut count = CHUNK;
            let st = unsafe { (self.api.DRS_EnumSettings)(self.h, p, start, &mut count, buf.as_mut_ptr()) };
            if st == nvapi::NVAPI_END_ENUMERATION {
                break;
            }
            self.ok(st)?;
            for s in &buf[..count as usize] {
                let v = Self::to_value(s);
                out.insert(v.id, v);
            }
            if count < CHUNK {
                break;
            }
            start += count;
        }
        Ok(out)
    }

    pub fn set_dword(&self, p: Handle, id: u32, value: u32) -> Result<()> {
        let mut s = nvapi::boxed_zeroed::<nvapi::NVDRS_SETTING>();
        s.version = nvapi::NVDRS_SETTING_VER;
        s.settingId = id;
        s.settingType = nvapi::NVDRS_DWORD_TYPE;
        let mut cur = s.current;
        cur.set_u32(value);
        s.current = cur;
        self.ok(unsafe { (self.api.DRS_SetSetting)(self.h, p, &mut *s) })
    }

    /// Returns a setting on this profile to NVIDIA's default (predefined or inherited) value.
    pub fn restore_default(&self, p: Handle, id: u32) -> Result<()> {
        let st = unsafe { (self.api.DRS_RestoreProfileDefaultSetting)(self.h, p, id) };
        if st == nvapi::NVAPI_SETTING_NOT_FOUND {
            return Ok(());
        }
        if st != nvapi::NVAPI_OK {
            // User-created profiles have no predefined values to restore; delete instead.
            let st2 = unsafe { (self.api.DRS_DeleteProfileSetting)(self.h, p, id) };
            if st2 == nvapi::NVAPI_SETTING_NOT_FOUND {
                return Ok(());
            }
            return self.ok(st2);
        }
        Ok(())
    }


    pub fn delete_profile(&self, p: Handle) -> Result<()> {
        self.ok(unsafe { (self.api.DRS_DeleteProfile)(self.h, p) })
    }

    pub fn export(&self, path: &Path) -> Result<()> {
        let w = nvapi::to_wide(&path.to_string_lossy());
        self.ok(unsafe { (self.api.DRS_SaveSettingsToFile)(self.h, w.as_ptr()) })
    }

    pub fn import(&self, path: &Path) -> Result<()> {
        let w = nvapi::to_wide(&path.to_string_lossy());
        self.ok(unsafe { (self.api.DRS_LoadSettingsFromFile)(self.h, w.as_ptr()) })?;
        self.save()
    }


}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { (self.api.DRS_DestroySession)(self.h) };
    }
}

#[derive(Clone)]
pub struct GpuInfo {
    pub driver_version: String,
    pub branch: String,
    pub gpus: Vec<(String, u32)>,
}

pub fn gpu_info() -> Result<GpuInfo> {
    let api = nvapi::load()?;
    let mut ver = 0u32;
    let mut branch: nvapi::ShortString = [0; 64];
    unsafe { (api.SYS_GetDriverAndBranchVersion)(&mut ver, &mut branch) };
    let bend = branch.iter().position(|&c| c == 0).unwrap_or(64);
    let mut handles: [Handle; 64] = [std::ptr::null_mut(); 64];
    let mut n = 0u32;
    unsafe { (api.EnumPhysicalGPUs)(&mut handles, &mut n) };
    let mut gpus = Vec::new();
    for h in &handles[..(n as usize).min(64)] {
        let mut name: nvapi::ShortString = [0; 64];
        unsafe { (api.GPU_GetFullName)(*h, &mut name) };
        let end = name.iter().position(|&c| c == 0).unwrap_or(64);
        let mut kb = 0u32;
        unsafe { (api.GPU_GetPhysicalFrameBufferSize)(*h, &mut kb) };
        gpus.push((String::from_utf8_lossy(&name[..end]).to_string(), kb));
    }
    Ok(GpuInfo {
        driver_version: format!("{}.{:02}", ver / 100, ver % 100),
        branch: String::from_utf8_lossy(&branch[..bend]).to_string(),
        gpus,
    })
}
