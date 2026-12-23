//! Everything that needs the API of Windows directly.

use gw2rpc_core::mumble::Link;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE,
    UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
    SW_SHOWNORMAL,
};

/// Text in the format of Windows, with a zero at the end.
fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain([0]).collect()
}

/// The memory into which a game writes its state.
pub struct SharedMemory {
    handle: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}

// SAFETY: Handles and views belong to the process, not to a thread, and are only read.
unsafe impl Send for SharedMemory {}

impl SharedMemory {
    /// Creates the memory if the game has not done so yet. It starts to write as soon as it exists.
    pub fn open(name: &str) -> Option<Self> {
        let name = wide(name);
        // SAFETY: The name ends with a zero and lives until the call returns.
        let handle = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                null(),
                PAGE_READWRITE,
                0,
                Link::SIZE as u32,
                name.as_ptr(),
            )
        };
        if handle.is_null() {
            return None;
        }
        // SAFETY: The handle is valid. The size makes sure that all of it can be read.
        let view = unsafe { MapViewOfFile(handle, FILE_MAP_READ, 0, 0, Link::SIZE) };
        if view.Value.is_null() {
            // SAFETY: The handle is valid and not used any more.
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self { handle, view })
    }

    pub fn read(&self) -> Link {
        let mut memory = [0; Link::SIZE];
        // SAFETY: The view has this size and stays valid as long as `self`. The game may write at
        // the same time. In the worst case, this mixes two states, which the next read corrects.
        unsafe {
            std::ptr::copy_nonoverlapping(
                self.view.Value.cast::<u8>(),
                memory.as_mut_ptr(),
                Link::SIZE,
            )
        };
        Link::parse(&memory)
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        // SAFETY: Both are valid and not used any more.
        unsafe {
            UnmapViewOfFile(self.view);
            CloseHandle(self.handle);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GameProcess {
    pub id: u32,
    /// The name of its shared memory. Several games need different ones.
    pub link: String,
}

#[derive(Default)]
pub struct Processes(System);

impl Processes {
    pub fn games(&mut self) -> Vec<GameProcess> {
        let details = ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet);
        self.0
            .refresh_processes_specifics(ProcessesToUpdate::All, true, details);

        let is_game = |name: &OsStr| {
            ["Gw2-64.exe", "Gw2.exe"]
                .iter()
                .any(|game| name.eq_ignore_ascii_case(game))
        };
        let mut games: Vec<_> = self
            .0
            .processes()
            .iter()
            .filter(|(_, process)| is_game(process.name()))
            .map(|(id, process)| {
                let arguments = process.cmd();
                let position = arguments
                    .iter()
                    .position(|argument| argument.eq_ignore_ascii_case("-mumble"));
                let link = position.and_then(|index| arguments.get(index + 1));
                let link = link.map_or("MumbleLink".into(), |name| {
                    name.to_string_lossy().into_owned()
                });
                GameProcess {
                    id: id.as_u32(),
                    link,
                }
            })
            .collect();
        games.sort_unstable_by_key(|game| game.id);
        games
    }
}

/// Exists as long as the program runs, so that a second one can notice it.
pub struct SingleInstance(#[allow(dead_code)] HANDLE);

impl SingleInstance {
    /// Returns nothing if the program is already running.
    pub fn acquire() -> Option<Self> {
        let name = wide("Local\\GW2RPC");
        // SAFETY: The name ends with a zero. The last error is read before anything can change it.
        let (handle, error) = unsafe { (CreateMutexW(null(), 0, name.as_ptr()), GetLastError()) };
        (!handle.is_null() && error != ERROR_ALREADY_EXISTS).then_some(Self(handle))
    }
}

pub fn show_info(text: &str) {
    message_box(text, MB_OK | MB_ICONINFORMATION);
}

pub fn show_error(text: &str) {
    message_box(text, MB_OK | MB_ICONERROR);
}

pub fn ask(question: &str) -> bool {
    message_box(question, MB_YESNO | MB_ICONINFORMATION) == IDYES
}

fn message_box(text: &str, style: u32) -> i32 {
    let (text, title) = (wide(text), wide("GW2RPC"));
    // SAFETY: Both texts end with a zero and live until the call returns.
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            style | MB_SETFOREGROUND,
        )
    }
}

pub fn open_in_browser(url: &str) {
    let (action, url) = (wide("open"), wide(url));
    // SAFETY: Both texts end with a zero and live until the call returns.
    unsafe {
        ShellExecuteW(
            null_mut(),
            action.as_ptr(),
            url.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
}
