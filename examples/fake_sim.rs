//! Stand-in simulator for testing DuckYoke without MSFS running.
//!
//! Listens on the default SimConnect pipe, acknowledges the open packet and
//! prints every axis event it receives:
//!
//! ```text
//! cargo run --example fake_sim
//! ```
//!
//! It cannot run next to the real simulator, which owns the same pipe.

use std::ffi::c_void;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};

const PIPE_NAME: &str = r"\\.\pipe\Microsoft Flight Simulator\SimConnect";
const PIPE_ACCESS_DUPLEX: u32 = 0x3;
const PIPE_UNLIMITED_INSTANCES: u32 = 255;

unsafe extern "system" {
    fn CreateNamedPipeW(
        name: *const u16,
        open_mode: u32,
        pipe_mode: u32,
        max_instances: u32,
        out_buffer: u32,
        in_buffer: u32,
        default_timeout: u32,
        security: *const c_void,
    ) -> HANDLE;
    fn ConnectNamedPipe(h: HANDLE, overlapped: *mut c_void) -> i32;
    fn ReadFile(h: HANDLE, buf: *mut u8, len: u32, read: *mut u32, overlapped: *mut c_void) -> i32;
    fn WriteFile(h: HANDLE, buf: *const u8, len: u32, written: *mut u32, overlapped: *mut c_void) -> i32;
}

fn read_exact(pipe: HANDLE, buffer: &mut [u8]) -> bool {
    let mut done = 0;
    while done < buffer.len() {
        let mut got = 0u32;
        let ok = unsafe {
            ReadFile(pipe, buffer[done..].as_mut_ptr(), (buffer.len() - done) as u32, &mut got, null_mut())
        };
        if ok == 0 || got == 0 {
            return false;
        }
        done += got as usize;
    }
    true
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn open_reply() -> Vec<u8> {
    let mut name = [0u8; 256];
    name[..8].copy_from_slice(b"fake_sim");
    let mut packet = Vec::new();
    packet.extend_from_slice(&308u32.to_le_bytes());
    packet.extend_from_slice(&4u32.to_le_bytes());
    packet.extend_from_slice(&2u32.to_le_bytes());
    packet.extend_from_slice(&name);
    packet.extend_from_slice(&[0u8; 40]);
    packet
}

fn serve(pipe: HANDLE, client: u32) {
    let mut names = std::collections::HashMap::new();
    let mut app = format!("client {client}");
    loop {
        let mut header = [0u8; 16];
        if !read_exact(pipe, &mut header) {
            println!("[{app}] disconnected");
            return;
        }
        let size = u32_at(&header, 0) as usize;
        let kind = u32_at(&header, 8) & 0x0FFF_FFFF;
        let mut payload = vec![0u8; size.saturating_sub(16)];
        if !read_exact(pipe, &mut payload) {
            return;
        }
        match kind {
            0x01 => {
                app = text(&payload[..256]);
                println!(
                    "[{app}] OPEN protocol={} alias={:?} version={:?}",
                    u32_at(&header, 4),
                    &payload[260..264],
                    [u32_at(&payload, 264), u32_at(&payload, 268), u32_at(&payload, 272), u32_at(&payload, 276)]
                );
                let reply = open_reply();
                let mut written = 0u32;
                unsafe { WriteFile(pipe, reply.as_ptr(), reply.len() as u32, &mut written, null_mut()) };
            }
            0x04 => {
                let name = text(&payload[4..]);
                println!("[{app}] MAP {} -> {name}", u32_at(&payload, 0));
                names.insert(u32_at(&payload, 0), name);
            }
            0x05 => {
                let event = u32_at(&payload, 4);
                let name = names.get(&event).cloned().unwrap_or_else(|| format!("event {event}"));
                println!("[{app}] EVENT {name} = {}", u32_at(&payload, 8) as i32);
            }
            other => println!("[{app}] packet type {other:#x}, {} payload bytes", payload.len()),
        }
    }
}

fn main() {
    let name: Vec<u16> = PIPE_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    println!("listening on {PIPE_NAME}");
    // Other SimConnect add-ons on this machine connect too, so every client
    // gets its own pipe instance and thread.
    for client in 1.. {
        let pipe = unsafe {
            CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, 0, PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, null())
        };
        if pipe == INVALID_HANDLE_VALUE {
            eprintln!("cannot create {PIPE_NAME}: is the real simulator running?");
            return;
        }
        unsafe { ConnectNamedPipe(pipe, null_mut()) };
        let pipe = pipe as usize;
        std::thread::spawn(move || {
            serve(pipe as HANDLE, client);
            unsafe { CloseHandle(pipe as HANDLE) };
        });
    }
}
