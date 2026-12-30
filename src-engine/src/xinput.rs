use windows::core::PCSTR;
use windows::Win32::Foundation::{ERROR_SUCCESS, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_STATE, XUSER_MAX_COUNT,
};

type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;

pub struct XInputPoller {
    get_state: XInputGetStateFn,
    _module: HMODULE,
}

unsafe impl Send for XInputPoller {}
unsafe impl Sync for XInputPoller {}

impl XInputPoller {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let candidates = [b"xinput1_4.dll\0".as_slice(), b"xinput1_3.dll\0", b"xinput9_1_0.dll\0"];
            for name in candidates {
                if let Ok(module) = LoadLibraryA(PCSTR(name.as_ptr())) {
                    if let Some(proc) = GetProcAddress(module, PCSTR(b"XInputGetState\0".as_ptr())) {
                        let get_state: XInputGetStateFn = std::mem::transmute(proc);
                        return Ok(Self {
                            get_state,
                            _module: module,
                        });
                    }
                }
            }
            Err("Failed to load any XInput DLL (xinput1_4.dll / xinput1_3.dll)".to_string())
        }
    }

    pub fn connected_slots(&self) -> [bool; 4] {
        let mut out = [false; 4];
        for i in 0..XUSER_MAX_COUNT {
            let mut state = XINPUT_STATE::default();
            let res = unsafe { (self.get_state)(i, &mut state) };
            out[i as usize] = res == ERROR_SUCCESS.0;
        }
        out
    }

    pub fn read_slot(&self, slot: u32) -> Option<XINPUT_GAMEPAD> {
        if slot >= XUSER_MAX_COUNT {
            return None;
        }
        let mut state = XINPUT_STATE::default();
        let res = unsafe { (self.get_state)(slot, &mut state) };
        if res == ERROR_SUCCESS.0 {
            Some(state.Gamepad)
        } else {
            None
        }
    }

    /// Find the first connected physical XInput slot that is not the excluded virtual ViGEm slot.
    pub fn find_physical_slot(&self, excluded_virtual_slot: Option<u32>) -> Option<u32> {
        for i in 0..XUSER_MAX_COUNT {
            if Some(i) == excluded_virtual_slot {
                continue;
            }
            if self.read_slot(i).is_some() {
                return Some(i);
            }
        }
        None
    }
}
