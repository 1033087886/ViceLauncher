//! Reads and writes one NVIDIA driver setting through NVAPI, the driver's own public interface.

/// What the driver uses for a program without a setting of its own.
#[cfg(any(target_os = "windows", test))]
const DEFAULT_MB: u32 = 512;

/// The driver's shader heap for programs with this file name, in MB. `None` without an NVIDIA
/// card and driver.
pub fn shader_heap_mb(exe: &str) -> Option<u32> {
    #[cfg(target_os = "windows")]
    return win::Driver::open()?.heap_mb(exe);
    #[cfg(not(target_os = "windows"))]
    {
        let _ = exe;
        None
    }
}

/// Raises the shader heap to `mb` for programs with these file names. A larger one is kept.
/// The driver only takes this from a program with administrator rights.
pub fn raise_shader_heap(exes: &[&str], mb: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    return win::Driver::open()
        .ok_or("No NVIDIA driver was found.")?
        .raise_heap(exes, mb);
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (exes, mb);
        Err("This setting is only in the Windows driver.".to_owned())
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod win {
    use super::DEFAULT_MB;
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };

    type Handle = *mut c_void;
    type Name = [u16; 2048];
    type Query = unsafe extern "C" fn(u32) -> *const c_void;

    // Function ids, struct sizes and offsets as in NVIDIA's published nvapi headers.
    const INITIALIZE: u32 = 0x0150_E828;
    const CREATE_SESSION: u32 = 0x0694_D52E;
    const DESTROY_SESSION: u32 = 0xDAD9_CFF8;
    const LOAD_SETTINGS: u32 = 0x375D_BD6B;
    const SAVE_SETTINGS: u32 = 0xFCBC_7E14;
    const FIND_PROFILE: u32 = 0x7E4A_9A0B;
    const CREATE_PROFILE: u32 = 0xCC17_6068;
    const FIND_APPLICATION: u32 = 0xEEE5_66B2;
    const CREATE_APPLICATION: u32 = 0x4347_A9DE;
    const GET_SETTING: u32 = 0x73BF_8338;
    const SET_SETTING: u32 = 0x577D_D202;
    const SHADER_HEAP: u32 = 0x001A_BC0F;
    const SETTING_NOT_FOUND: i32 = -160;
    const EXECUTABLE_NOT_FOUND: i32 = -166;
    const VERSION_1: u32 = 1 << 16;
    const APPLICATION_SIZE: usize = 12_296;
    const APPLICATION_NAME: usize = 8;
    const APPLICATION_FRIENDLY_NAME: usize = APPLICATION_NAME + 4_096;
    const PROFILE_SIZE: usize = 4_116;
    const PROFILE_NAME: usize = 4;
    const PROFILE_GPUS: usize = 4_100;
    const SETTING_SIZE: usize = 12_320;
    const SETTING_ID: usize = 4_100;
    const SETTING_VALUE: usize = 8_220;

    /// The driver profile for programs the driver does not know yet.
    const PROFILE: &str = "ViceLauncher GTA VI ports";

    fn name(text: &str) -> Name {
        let mut name = [0u16; 2048];
        for (slot, unit) in name.iter_mut().take(2047).zip(text.encode_utf16()) {
            *slot = unit;
        }
        name
    }

    /// Writes `text` into a struct at this byte offset. Windows is little-endian.
    fn put_name(into: &mut [u32], offset: usize, text: &str) {
        for (slot, pair) in into[offset / 4..].iter_mut().zip(name(text).chunks(2)) {
            *slot = u32::from(pair[0]) | u32::from(pair[1]) << 16;
        }
    }

    fn done(what: &str, status: i32) -> Result<(), String> {
        match status {
            0 => Ok(()),
            code => Err(format!("The NVIDIA driver could not {what} (code {code}).")),
        }
    }

    /// An open settings session, closed again on drop.
    pub struct Driver {
        query: Query,
        session: Handle,
    }

    // SAFETY, for the whole block: the library comes from System32 only. Every function is called
    // with the signature of the nvapi headers, on buffers of the size its struct version states,
    // which outlive the call.
    impl Driver {
        pub fn open() -> Option<Self> {
            let dll: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
            unsafe {
                let library =
                    LoadLibraryExW(dll.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
                if library.is_null() {
                    return None;
                }
                let query = GetProcAddress(library, c"nvapi_QueryInterface".as_ptr().cast())?;
                let query: Query = std::mem::transmute(query);
                let initialize = query(INITIALIZE);
                let create = query(CREATE_SESSION);
                if initialize.is_null() || create.is_null() {
                    return None;
                }
                let initialize: unsafe extern "C" fn() -> i32 = std::mem::transmute(initialize);
                let create: unsafe extern "C" fn(*mut Handle) -> i32 = std::mem::transmute(create);
                let mut session: Handle = null_mut();
                if initialize() != 0 || create(&mut session) != 0 {
                    return None;
                }
                let driver = Self { query, session };
                (driver.on_session(LOAD_SETTINGS) == Some(0)).then_some(driver)
            }
        }

        fn find(&self, id: u32) -> Option<*const c_void> {
            let found = unsafe { (self.query)(id) };
            (!found.is_null()).then_some(found)
        }

        /// Calls a function that takes only the session.
        fn on_session(&self, id: u32) -> Option<i32> {
            unsafe {
                let call: unsafe extern "C" fn(Handle) -> i32 = std::mem::transmute(self.find(id)?);
                Some(call(self.session))
            }
        }

        /// The profile this program belongs to; `Some(None)` when it has none.
        fn profile_of(&self, exe: &str) -> Option<Option<Handle>> {
            let mut profile: Handle = null_mut();
            let mut app = [0u32; APPLICATION_SIZE / 4];
            app[0] = APPLICATION_SIZE as u32 | VERSION_1;
            let status = unsafe {
                let find: unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut u32) -> i32 =
                    std::mem::transmute(self.find(FIND_APPLICATION)?);
                find(
                    self.session,
                    name(exe).as_ptr(),
                    &mut profile,
                    app.as_mut_ptr(),
                )
            };
            match status {
                0 => Some(Some(profile)),
                EXECUTABLE_NOT_FOUND => Some(None),
                _ => None,
            }
        }

        pub fn heap_mb(&self, exe: &str) -> Option<u32> {
            let Some(profile) = self.profile_of(exe)? else {
                return Some(DEFAULT_MB);
            };
            Some(match self.number(profile, SHADER_HEAP)? {
                Some(bytes) => bytes >> 20,
                None => DEFAULT_MB,
            })
        }

        /// One setting of a profile; `Some(None)` when the profile does not set it.
        fn number(&self, profile: Handle, id: u32) -> Option<Option<u32>> {
            let mut setting = [0u32; SETTING_SIZE / 4];
            setting[0] = SETTING_SIZE as u32 | VERSION_1;
            let status = unsafe {
                let get: unsafe extern "C" fn(Handle, Handle, u32, *mut u32) -> i32 =
                    std::mem::transmute(self.find(GET_SETTING)?);
                get(self.session, profile, id, setting.as_mut_ptr())
            };
            match status {
                0 => Some(Some(setting[SETTING_VALUE / 4])),
                SETTING_NOT_FOUND => Some(None),
                _ => None,
            }
        }

        pub fn raise_heap(&self, exes: &[&str], mb: u32) -> Result<(), String> {
            for exe in exes {
                if self.heap_mb(exe).is_some_and(|heap| heap >= mb) {
                    continue;
                }
                let profile = match self
                    .profile_of(exe)
                    .ok_or("The NVIDIA driver did not answer.")?
                {
                    Some(profile) => profile,
                    None => self.add_program(exe)?,
                };
                self.set_number(profile, SHADER_HEAP, mb << 20)?;
            }
            done(
                "save the shader heap",
                self.on_session(SAVE_SETTINGS).ok_or(TOO_OLD)?,
            )
        }

        /// Changes this session only, until it is saved.
        fn set_number(&self, profile: Handle, id: u32, value: u32) -> Result<(), String> {
            // Type 0 is a plain number, which the zeroed struct already says.
            let mut setting = [0u32; SETTING_SIZE / 4];
            setting[0] = SETTING_SIZE as u32 | VERSION_1;
            setting[SETTING_ID / 4] = id;
            setting[SETTING_VALUE / 4] = value;
            let status = unsafe {
                let set: unsafe extern "C" fn(Handle, Handle, *mut u32) -> i32 =
                    std::mem::transmute(self.find(SET_SETTING).ok_or(TOO_OLD)?);
                set(self.session, profile, setting.as_mut_ptr())
            };
            done("change the setting", status)
        }

        /// Puts a program the driver does not know in the launcher's own profile.
        fn add_program(&self, exe: &str) -> Result<Handle, String> {
            let mut profile: Handle = null_mut();
            unsafe {
                let find: unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> i32 =
                    std::mem::transmute(self.find(FIND_PROFILE).ok_or(TOO_OLD)?);
                if find(self.session, name(PROFILE).as_ptr(), &mut profile) != 0 {
                    let mut info = [0u32; PROFILE_SIZE / 4];
                    info[0] = PROFILE_SIZE as u32 | VERSION_1;
                    put_name(&mut info, PROFILE_NAME, PROFILE);
                    info[PROFILE_GPUS / 4] = 1; // GeForce
                    let create: unsafe extern "C" fn(Handle, *mut u32, *mut Handle) -> i32 =
                        std::mem::transmute(self.find(CREATE_PROFILE).ok_or(TOO_OLD)?);
                    done(
                        "make a profile",
                        create(self.session, info.as_mut_ptr(), &mut profile),
                    )?;
                }
                let mut app = [0u32; APPLICATION_SIZE / 4];
                app[0] = APPLICATION_SIZE as u32 | VERSION_1;
                put_name(&mut app, APPLICATION_NAME, exe);
                put_name(&mut app, APPLICATION_FRIENDLY_NAME, exe);
                let create: unsafe extern "C" fn(Handle, Handle, *mut u32) -> i32 =
                    std::mem::transmute(self.find(CREATE_APPLICATION).ok_or(TOO_OLD)?);
                done(
                    "add the program",
                    create(self.session, profile, app.as_mut_ptr()),
                )?;
            }
            Ok(profile)
        }
    }

    const TOO_OLD: &str = "This NVIDIA driver is too old for the shader heap setting.";

    impl Drop for Driver {
        fn drop(&mut self) {
            self.on_session(DESTROY_SESSION);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Changes the session in memory only: nothing is saved, so the driver keeps its settings.
        /// The heap itself takes administrator rights even for that, so this uses vertical sync.
        #[test]
        fn a_new_program_keeps_the_setting_it_is_given() {
            const VSYNC: u32 = 0x00A8_79CF;
            const FORCE_OFF: u32 = 0x0841_6747;
            let Some(driver) = Driver::open() else {
                return; // no NVIDIA driver on this PC
            };
            let exe = "vicelauncher-no-such-program.exe";
            assert_eq!(driver.heap_mb(exe), Some(DEFAULT_MB));
            let profile = driver.add_program(exe).unwrap();
            let found = driver.profile_of(exe).unwrap().unwrap();
            driver.set_number(profile, VSYNC, FORCE_OFF).unwrap();
            assert_eq!(driver.number(found, VSYNC), Some(Some(FORCE_OFF)));
            assert_eq!(driver.heap_mb(exe), Some(DEFAULT_MB));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_program_the_driver_does_not_know_has_the_default() {
        // `None` on a PC without an NVIDIA driver.
        if let Some(heap) = super::shader_heap_mb("vicelauncher-no-such-program.exe") {
            assert_eq!(heap, super::DEFAULT_MB);
        }
    }
}
