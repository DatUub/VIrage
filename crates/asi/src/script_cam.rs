//! Hold one real script camera while a run drives the camera (Warmup and
//! Measuring), so the game does not start its idle cinematic camera (#178).
//!
//! VIrage draws its flight by overwriting the committed `camFrame`, so the
//! game sees the gameplay camera with an idle player and starts its idle
//! cinematic camera (letterbox bars, then a cutscene-like shot of the player
//! at hand-back) after about 40 s. A rendering script camera puts the script
//! camera director (`0x1499FECF0`) in state 1, which the idle gate
//! `FUN_1401A1F00` reports as block reason 0x1BB, so the idle camera never
//! starts. The committed frame is still overwritten by the camera hook, so
//! the image stays VIrage's.
//!
//! In harness mode no script thread with a script handler is alive at run
//! start, and the natives register the camera as a resource of the running
//! script. So the camera is made through the director functions the natives
//! themselves use, without the script-resource bookkeeping, and destroyed the
//! same way:
//!
//! * create: `FUN_145A734C0(director, hash)`: builds the camera, appends it
//!   to the director's camera list, returns its handle;
//! * check: `FUN_141DD2290(director, cam)`: the handle is in that list;
//! * position: `FUN_145DAD4B0(cam, &vec4, 0)` (SET_CAM_COORD body);
//! * activate / deactivate: `FUN_145A73410` / `FUN_145A73450(director, cam)`
//!   (SET_CAM_ACTIVE bodies);
//! * render: `FUN_145B7EB50` (RENDER_SCRIPT_CAMS body, already used by VIrage);
//! * destroy: `FUN_1457F3240(director, cam)`: removes it from the list and
//!   deletes it.
//!
//! All on the script thread (VIrage's script tick), like the natives. Every
//! site is checked before the first use; a mismatch only turns this off.

use std::sync::Mutex;

use crate::title::CodeSite;

const fn site(name: &'static str, rva: usize, bytes: &'static [u8]) -> CodeSite {
    CodeSite { name, rva, bytes }
}
pub(crate) const CREATE: CodeSite = site(
    "camScriptDirector create camera (FUN_145A734C0)",
    0x05a7_34c0,
    &[
        0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x80, 0x3D, 0xCB, 0xC4, 0x10, 0x05, 0x01, 0x75, 0x66,
        0x48, 0x89, 0xCF, 0x89, 0xD1, 0xBA, 0x88, 0xCE, 0x12,
    ],
);
pub(crate) const OWNS: CodeSite = site(
    "camScriptDirector owns camera (FUN_141DD2290)",
    0x01dd_2290,
    &[
        0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x85, 0xD2, 0x78, 0x32, 0x4C, 0x8B, 0x0D, 0x4F, 0x0F,
        0xC9, 0x07, 0x41, 0x89, 0xD0, 0x41, 0xC1, 0xE8, 0x08,
    ],
);
pub(crate) const SET_COORD: CodeSite = site(
    "SET_CAM_COORD body (FUN_145DAD4B0)",
    0x05da_d4b0,
    &[
        0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x44, 0x89, 0xC3, 0x48, 0x89, 0xD7, 0x89,
        0xCD, 0xE8, 0x6B, 0x7B, 0xAA, 0xFF, 0x48, 0x85, 0xC0,
    ],
);
pub(crate) const ACTIVATE: CodeSite = site(
    "SET_CAM_ACTIVE(true) body (FUN_145A73410)",
    0x05a7_3410,
    &[
        0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x89, 0xD7, 0x48, 0x89, 0xCE, 0xE8, 0x30, 0x00, 0x00,
        0x00, 0x89, 0xF9, 0xE8, 0xB9, 0x75, 0x0C, 0xFC, 0x48,
    ],
);
pub(crate) const DEACTIVATE: CodeSite = site(
    "SET_CAM_ACTIVE(false) body (FUN_145A73450)",
    0x05a7_3450,
    &[
        0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xCE, 0x89, 0xD1, 0xE8,
        0x7D, 0x75, 0x0C, 0xFC, 0x48, 0x85, 0xC0, 0x74, 0x0A,
    ],
);
pub(crate) const DESTROY: CodeSite = site(
    "camScriptDirector destroy camera (FUN_1457F3240)",
    0x057f_3240,
    &[
        0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x89, 0xCE, 0x89, 0xD1, 0xE8, 0x8F, 0x77,
        0x34, 0xFC, 0x48, 0x85, 0xC0, 0x74, 0x57, 0x48, 0x8D,
    ],
);
pub(crate) const RENDER: CodeSite = site(
    "RENDER_SCRIPT_CAMS body (FUN_145B7EB50)",
    0x05b7_eb50,
    &[
        0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x44, 0x89, 0xC0, 0x40, 0x8A,
        0xAC, 0x24, 0x90, 0x00, 0x00, 0x00, 0x44, 0x8B, 0xB4,
    ],
);
/// Every site, checked whole at run time before the first use. None is
/// patched; a mismatch turns the feature off (never fails setup).
pub(crate) const SITES: &[CodeSite] =
    &[CREATE, OWNS, SET_COORD, ACTIVATE, DEACTIVATE, DESTROY, RENDER];

/// `joaat("DEFAULT_SCRIPTED_CAMERA")`.
const SCRIPTED_CAMERA: u32 = 0x0192_86a9;
const SCRIPT_DIRECTOR: usize = 0x099f_ecf0;
const CINEMATIC_DIRECTOR: usize = 0x098c_1478;

type DirCamFn = unsafe extern "system" fn(usize, u32) -> u32;
type DirCamVoidFn = unsafe extern "system" fn(usize, u32);
type OwnsFn = unsafe extern "system" fn(usize, u32) -> u8;
type CoordFn = unsafe extern "system" fn(u32, *const Vec4, u8);
type RenderFn = unsafe extern "system" fn(u8, u8, u32, u32, u8, u32);

#[repr(C, align(16))]
struct Vec4([f32; 4]);


struct State {
    cam: Option<u32>,
    pos: Option<[f32; 3]>,
    failed: bool,
}
static STATE: Mutex<State> = Mutex::new(State {
    cam: None,
    pos: None,
    failed: false,
});

/// Camera hook: the flight position just written into the committed frame.
pub(crate) fn note_pose(pos: [f32; 3], _fov: Option<f32>) {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).pos = Some(pos);
}

fn matches(base: usize, s: &CodeSite) -> bool {
    let mut buf = vec![0; s.bytes.len()];
    crate::mem::read_into(base + s.rva, &mut buf) && buf == s.bytes
}
fn director(base: usize) -> Option<usize> {
    let d = crate::mem::read_u64(base + SCRIPT_DIRECTOR)?;
    crate::mem::ptr_ok(d).then_some(d as usize)
}
fn gate(base: usize) -> String {
    let rd = |g: usize| crate::mem::read_u64(base + g).unwrap_or(0) as usize;
    let d = rd(CINEMATIC_DIRECTOR);
    let s = rd(SCRIPT_DIRECTOR);
    format!(
        "gate={:?} script_director 25e={:?} 258={:?} 230={:x}",
        crate::mem::read_u32(d + 0x3c4),
        crate::mem::read_u8(s + 0x25e),
        crate::mem::read_u32(s + 0x258),
        crate::mem::read_u64(s + 0x230).unwrap_or(0)
    )
}
fn owns(base: usize, dir: usize, cam: u32) -> bool {
    // SAFETY: verified FUN_141DD2290 (director, handle) -> bool; it only
    // looks the handle up in the camera pool and the director's list.
    unsafe { std::mem::transmute::<usize, OwnsFn>(base + OWNS.rva)(dir, cam) != 0 }
}
fn set_coord(base: usize, cam: u32, [x, y, z]: [f32; 3]) {
    let v = Vec4([x, y, z, 0.0]);
    // SAFETY: verified SET_CAM_COORD body (handle, &vec4, flag); it checks
    // the handle itself and reads 16 bytes at the pointer.
    unsafe { std::mem::transmute::<usize, CoordFn>(base + SET_COORD.rva)(cam, &v, 0) };
}
fn render(base: usize, on: bool) {
    // SAFETY: verified RENDER_SCRIPT_CAMS body, the call VIrage already
    // makes at hand-back (render, no ease, the reference arguments).
    unsafe { std::mem::transmute::<usize, RenderFn>(base + RENDER.rva)(u8::from(on), 0, 0, 1, 0, 0) };
}

/// Script tick: `active` while a run drives the camera.
pub(crate) fn tick(base: usize, active: bool) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    match (active, s.cam) {
        (true, None) => {
            let Some(pos) = s.pos else { return };
            if s.failed {
                return;
            }
            let bad: Vec<&str> = SITES
                .iter()
                .filter(|x| !matches(base, x))
                .map(|x| x.name)
                .collect();
            let dir = director(base);
            let Some(dir) = dir.filter(|_| bad.is_empty()) else {
                s.failed = true;
                crate::info!("script cam: not used (sites changed: {bad:?}; director {dir:?})");
                return;
            };
            let before = gate(base);
            // SAFETY: verified FUN_145A734C0 (director, camera hash) -> handle
            // or 0xFFFFFFFF; the director pointer checked above.
            let cam = unsafe {
                std::mem::transmute::<usize, DirCamFn>(base + CREATE.rva)(dir, SCRIPTED_CAMERA)
            };
            if cam == u32::MAX || !owns(base, dir, cam) {
                s.failed = true;
                crate::info!("script cam: create failed ({cam:#x}) {before}");
                return;
            }
            set_coord(base, cam, pos);
            // SAFETY: verified SET_CAM_ACTIVE(true) body (director, handle),
            // the handle owned by the director (checked above).
            unsafe { std::mem::transmute::<usize, DirCamVoidFn>(base + ACTIVATE.rva)(dir, cam) };
            render(base, true);
            s.cam = Some(cam);
            crate::info!(
                "script cam: created {cam:#x} at {pos:?}; before {before}; after {}",
                gate(base)
            );
        }
        (true, Some(cam)) => {
            if let (Some(pos), Some(dir)) = (s.pos, director(base))
                && owns(base, dir, cam)
            {
                set_coord(base, cam, pos);
            }
        }
        (false, Some(cam)) => {
            let before = gate(base);
            render(base, false);
            let owned = director(base).filter(|&d| owns(base, d, cam));
            if let Some(dir) = owned {
                // SAFETY: verified SET_CAM_ACTIVE(false) body and the
                // director's destroy (FUN_1457F3240), both (director, handle),
                // for a handle the director still owns.
                unsafe {
                    std::mem::transmute::<usize, DirCamVoidFn>(base + DEACTIVATE.rva)(dir, cam);
                    std::mem::transmute::<usize, DirCamVoidFn>(base + DESTROY.rva)(dir, cam);
                }
            }
            s.cam = None;
            s.pos = None;
            crate::info!(
                "script cam: destroyed {cam:#x} (still owned: {}); before {before}; after {}",
                owned.is_some(),
                gate(base)
            );
        }
        (false, None) => s.pos = None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sites_and_hash() {
        for s in SITES {
            assert_eq!(s.bytes.len(), 24, "{}", s.name);
        }
        let h = "default_scripted_camera".bytes().fold(0u32, |mut h, c| {
            h = h.wrapping_add(u32::from(c));
            h = h.wrapping_add(h << 10);
            h ^ (h >> 6)
        });
        let h = h.wrapping_add(h << 3);
        let h = h ^ (h >> 11);
        assert_eq!(h.wrapping_add(h << 15), SCRIPTED_CAMERA);
        assert_eq!(std::mem::align_of::<Vec4>(), 16);
    }
}
