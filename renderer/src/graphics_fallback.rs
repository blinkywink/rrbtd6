//! When the graphics can't start (no OpenGL context, or a shader the driver won't compile), the
//! crash dialog says so in plain words, names the graphics card and its driver, and suggests a
//! driver update, instead of the window just disappearing.
//!
//! RRBTD6_FORCE_GRAPHICS_FAILURE=context|shader makes the game fail that way before its window
//! opens, to check the message (with RRBTD6_AUTOTEST the dialog's text goes to stderr instead).

/// The env var that forces a graphics failure at start.
pub const FORCE: &str = "RRBTD6_FORCE_GRAPHICS_FAILURE";

/// The forced failure, if RRBTD6_FORCE_GRAPHICS_FAILURE asks for one: a panic like the real one.
pub fn forced() {
    match std::env::var(FORCE).as_deref() {
        Ok("context") => panic!("graphics: couldn't create an OpenGL 3.1 context (forced by {FORCE}=context)"),
        Ok("shader") => panic!("graphics: Fragment shader error:\n0:1: forced by {FORCE}=shader"),
        _ => {}
    }
}

/// Whether a panic's reason (with its location, `platform::panic_reason`) is the graphics not
/// starting: the OpenGL context (WGL, GLX, EGL, a window system), a GL function the driver
/// lacks, or a shader it won't compile or link.
pub fn is_graphics_failure(reason: &str) -> bool {
    let at = |file: &str| reason.contains(&format!("native\\{file}")) || reason.contains(&format!("native/{file}"));
    reason.starts_with("graphics:")
        || reason.starts_with("WGL:")
        || (reason.contains("miniquad") && ["gl.rs", "windows", "linux_x11", "linux_wayland", "egl.rs", "macos.rs", "apple"].iter().any(|f| at(f)))
        || ["CompilationError {", "LinkError(", " shader error:\n"].iter().any(|s| reason.contains(s))
}

/// The dialog's title and text for a graphics failure. `gpu`: the card and driver, if known.
pub fn text(reason: &str, gpu: Option<&str>) -> (&'static str, String) {
    let card = gpu.unwrap_or("unknown (no graphics driver found)");
    let lower = card.to_ascii_lowercase();
    let update = if lower.contains("nvidia") {
        "Install the latest driver for your graphics card from nvidia.com/drivers (or GeForce Experience)."
    } else if lower.contains("amd") || lower.contains("radeon") {
        "Install the latest driver for your graphics card from amd.com/support (AMD Software)."
    } else if lower.contains("intel") {
        "Install the latest driver for your graphics from intel.com/support (Intel Driver & Support Assistant)."
    } else if cfg!(target_os = "linux") {
        "Install your system's graphics driver (Mesa 21 or newer, or NVIDIA's driver) and restart."
    } else if cfg!(target_os = "macos") {
        "Update macOS (Apple menu > System Settings > General > Software Update)."
    } else {
        "Install the latest driver for your graphics card from NVIDIA, AMD or Intel (or through Windows Update)."
    };
    let text = format!(
        "RustTD6 couldn't start its graphics.\n\nGraphics: {card}\n\nIt needs a graphics driver with OpenGL 3.1 or newer, which every PC that \
         runs BTD6 has once its graphics driver is installed.\n\nWhat to do:\n\
         \u{2022} {update}\n\
         \u{2022} If you are connected through Remote Desktop or a virtual machine, start RustTD6 on the PC itself.\n\n\
         Technical detail: {reason}"
    );
    ("RustTD6: graphics driver needed", text)
}

/// The graphics card and its driver, read from the system (no OpenGL needed, as it may be what
/// failed): "NVIDIA GeForce GTX 1060 (driver 31.0.15.3623)".
pub fn gpu() -> Option<String> {
    #[cfg(windows)]
    return windows_gpu();
    #[cfg(target_os = "linux")]
    return linux_gpu(std::path::Path::new("/sys/class/drm"), std::path::Path::new("/sys/module"));
    #[cfg(target_os = "macos")]
    return macos_gpu();
    #[allow(unreachable_code)]
    None
}

#[cfg(windows)]
fn windows_gpu() -> Option<String> {
    #[repr(C)]
    struct DisplayDevice { cb: u32, name: [u16; 32], string: [u16; 128], flags: u32, id: [u16; 128], key: [u16; 128] }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumDisplayDevicesW(device: *const u16, index: u32, out: *mut DisplayDevice, flags: u32) -> i32;
    }
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, ty: *mut u32, data: *mut u16, size: *mut u32) -> i32;
    }
    let s = |w: &[u16]| String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())]);
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let mut found: Option<(String, String)> = None;
    for i in 0..16 {
        let mut d = DisplayDevice { cb: std::mem::size_of::<DisplayDevice>() as u32, name: [0; 32], string: [0; 128], flags: 0, id: [0; 128], key: [0; 128] };
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut d, 0) } == 0 {
            break;
        }
        // The one showing the desktop first (DISPLAY_DEVICE_PRIMARY_DEVICE), else the first.
        if found.is_none() || d.flags & 0x4 != 0 {
            found = Some((s(&d.string), s(&d.key)));
            if d.flags & 0x4 != 0 {
                break;
            }
        }
    }
    let (name, key) = found.filter(|(n, _)| !n.is_empty())?;
    // DeviceKey is "\Registry\Machine\System\...\Video\{guid}\0000", where DriverVersion is.
    let sub = key.get("\\Registry\\Machine\\".len()..).filter(|_| key.to_ascii_lowercase().starts_with("\\registry\\machine\\"));
    let version = sub.and_then(|sub| {
        let mut buf = [0u16; 64];
        let mut size = std::mem::size_of_val(&buf) as u32;
        // HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ
        let r = unsafe { RegGetValueW(0x80000002u32 as i32 as isize, wide(sub).as_ptr(), wide("DriverVersion").as_ptr(), 0x2, std::ptr::null_mut(), buf.as_mut_ptr(), &mut size) };
        (r == 0).then(|| s(&buf))
    });
    Some(match version {
        Some(v) if !v.is_empty() => format!("{name} (driver {v})"),
        _ => name,
    })
}

/// Linux: the first graphics card under /sys/class/drm (`drm`), named by its PCI vendor, with its
/// kernel driver and, for NVIDIA's, its version (from `modules`, /sys/module).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn linux_gpu(drm: &std::path::Path, modules: &std::path::Path) -> Option<String> {
    let mut cards: Vec<_> = std::fs::read_dir(drm).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("card") && !n.contains('-')))
        .collect();
    cards.sort();
    cards.into_iter().find_map(|card| {
        let dev = card.join("device");
        let vendor = std::fs::read_to_string(dev.join("vendor")).ok()?;
        let vendor = match vendor.trim() {
            "0x10de" => "NVIDIA",
            "0x1002" | "0x1022" => "AMD",
            "0x8086" => "Intel",
            "0x1af4" | "0x15ad" | "0x80ee" | "0x1234" => "Virtual machine",
            other => return Some(format!("graphics card {other}")),
        };
        let uevent = std::fs::read_to_string(dev.join("uevent")).unwrap_or_default();
        let driver = uevent.lines().find_map(|l| l.strip_prefix("DRIVER=")).map(str::to_string);
        Some(match driver {
            Some(d) => match std::fs::read_to_string(modules.join(&d).join("version")) {
                Ok(v) if !v.trim().is_empty() => format!("{vendor} graphics (driver {d} {})", v.trim()),
                _ => format!("{vendor} graphics (driver {d})"),
            },
            None => format!("{vendor} graphics (no driver loaded)"),
        })
    })
}

#[cfg(target_os = "macos")]
fn macos_gpu() -> Option<String> {
    let out = std::process::Command::new("system_profiler").arg("SPDisplaysDataType").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().find_map(|l| l.trim().strip_prefix("Chipset Model:")).map(|m| m.trim().to_string()).filter(|m| !m.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_fallback_knows_a_graphics_failure() {
        for r in [
            "graphics: couldn't create an OpenGL 3.1 context (forced by RRBTD6_FORCE_GRAPHICS_FAILURE=context)",
            "WGL: ARB_create_context required!\n(vendor\\miniquad\\src\\native\\windows\\wgl.rs:401:13)",
            "called `Option::unwrap()` on a `None` value\n(C:\\x\\vendor\\miniquad\\src\\native\\gl.rs:324:17)",
            "XOpenDisplay() failed!\n(vendor/miniquad/src/native/linux_x11.rs:660:13)",
            "surface creation failed\n(vendor/miniquad/src/native/linux_x11.rs:571:9)",
            "called `Result::unwrap()` on an `Err` value: CompilationError { shader_type: Fragment, error_message: \"0:3: x\" }\n(renderer/src/anim.rs:110:5)",
            "called `Result::unwrap()` on an `Err` value: LinkError(\"glCreateProgram failed\")\n(renderer/src/fx.rs:130:9)",
            "graphics: Fragment shader error:\n0:1: forced by RRBTD6_FORCE_GRAPHICS_FAILURE=shader",
        ] {
            assert!(is_graphics_failure(r), "{r}");
        }
        for r in ["index out of bounds\n(renderer\\src\\game.rs:1:1)", "The game data (local_extracted/game/game.json) is missing.\n(renderer/src/main.rs:1:1)"] {
            assert!(!is_graphics_failure(r), "{r}");
        }
    }

    #[test]
    fn graphics_fallback_names_the_card_and_its_driver_site() {
        let (title, t) = text("WGL: x", Some("NVIDIA GeForce GTX 1060 (driver 31.0.15.3623)"));
        assert_eq!(title, "RustTD6: graphics driver needed");
        assert!(t.contains("Graphics: NVIDIA GeForce GTX 1060 (driver 31.0.15.3623)"), "{t}");
        assert!(t.contains("nvidia.com/drivers") && t.contains("Technical detail: WGL: x"), "{t}");
        assert!(text("x", Some("AMD Radeon RX 580")).1.contains("amd.com/support"));
        assert!(text("x", Some("Intel(R) UHD Graphics 620")).1.contains("intel.com/support"));
        let (_, t) = text("x", None);
        assert!(t.contains("Graphics: unknown"), "{t}");
    }

    #[test]
    fn graphics_fallback_reads_a_linux_card() {
        let dir = std::env::temp_dir().join(format!("rrbtd6-gpu-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (drm, modules) = (dir.join("drm"), dir.join("module"));
        let card = |name: &str, vendor: &str, driver: Option<&str>| {
            let dev = drm.join(name).join("device");
            std::fs::create_dir_all(&dev).unwrap();
            std::fs::write(dev.join("vendor"), format!("{vendor}\n")).unwrap();
            std::fs::write(dev.join("uevent"), driver.map(|d| format!("DRIVER={d}\nPCI_ID=X\n")).unwrap_or_default()).unwrap();
        };
        assert_eq!(linux_gpu(&drm, &modules), None);
        // A connector (card0-HDMI-A-1) is no card; the first card wins.
        std::fs::create_dir_all(drm.join("card0-HDMI-A-1")).unwrap();
        card("card1", "0x8086", Some("i915"));
        assert_eq!(linux_gpu(&drm, &modules).as_deref(), Some("Intel graphics (driver i915)"));
        card("card0", "0x10de", Some("nvidia"));
        std::fs::create_dir_all(modules.join("nvidia")).unwrap();
        std::fs::write(modules.join("nvidia").join("version"), "550.54.14\n").unwrap();
        assert_eq!(linux_gpu(&drm, &modules).as_deref(), Some("NVIDIA graphics (driver nvidia 550.54.14)"));
        card("card0", "0x1002", None);
        assert_eq!(linux_gpu(&drm, &modules).as_deref(), Some("AMD graphics (no driver loaded)"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
