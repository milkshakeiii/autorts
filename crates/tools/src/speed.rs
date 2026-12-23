//! How fast this machine runs the tools.

/// Asks Windows not to take this for something idling in the background, and lets whatever
/// else is wanted go first. A program without a window of its own is otherwise kept to the
/// processor's slow cores, however many of the quick ones stand idle: on 2026-12-22 everything
/// four builders ran shared sixteen slow ones. (The older bots' matches come out the same: only
/// how long they take is different.)
#[cfg(windows)]
pub fn at_full_speed() {
    #[repr(C)]
    struct Throttling {
        version: u32,
        control: u32,
        state: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn SetProcessInformation(process: *mut std::ffi::c_void, class: i32, information: *const std::ffi::c_void, size: u32) -> i32;
        fn SetPriorityClass(process: *mut std::ffi::c_void, class: u32) -> i32;
    }
    // (`ProcessPowerThrottling`, and in it the say over the speed it's run at, and no to
    // throttling.)
    let none = Throttling { version: 1, control: 1, state: 0 };
    const BELOW_NORMAL: u32 = 0x4000;
    // Sound: the calls are Windows' own, and what's passed outlives them. (If one's refused, the
    // tools are only slower, or in the way.)
    unsafe {
        SetProcessInformation(GetCurrentProcess(), 4, (&raw const none).cast(), std::mem::size_of::<Throttling>() as u32);
        SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL);
    }
}

#[cfg(not(windows))]
pub fn at_full_speed() {}
