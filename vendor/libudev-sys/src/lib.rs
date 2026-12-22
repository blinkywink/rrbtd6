//! libudev, opened when it is first used (see README.md). Without the library every function
//! returns what libudev returns on failure: null, or a negative error.
#![allow(non_camel_case_types, clippy::missing_safety_doc)]

use libc::{c_char, c_int, c_void};
use std::sync::OnceLock;

macro_rules! handles {
    ($($name:ident)*) => { $(#[repr(C)] pub struct $name { _private: [u8; 0] })* };
}
handles! { udev udev_list_entry udev_device udev_monitor udev_enumerate }

macro_rules! functions {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty = $missing:expr;)*) => {
        struct Table { $($name: unsafe extern "C" fn($($ty),*) -> $ret,)* }

        /// Every function, or None when the library or one of them is missing.
        fn open(library: &std::ffi::CStr) -> Option<Table> {
            unsafe {
                let handle = libc::dlopen(library.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
                if handle.is_null() { return None; }
                Some(Table { $($name: {
                    let symbol = libc::dlsym(handle, concat!(stringify!($name), "\0").as_ptr() as *const c_char);
                    if symbol.is_null() { return None; }
                    std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($ty),*) -> $ret>(symbol)
                },)* })
            }
        }

        fn table() -> Option<&'static Table> {
            static TABLE: OnceLock<Option<Table>> = OnceLock::new();
            TABLE.get_or_init(|| open(c"libudev.so.1").or_else(|| open(c"libudev.so.0"))).as_ref()
        }

        $(pub unsafe fn $name($($arg: $ty),*) -> $ret {
            match table() { Some(t) => (t.$name)($($arg),*), None => $missing }
        })*
    };
}

const NULL: *mut c_void = std::ptr::null_mut();

functions! {
    fn udev_new() -> *mut udev = NULL.cast();
    fn udev_ref(udev: *mut udev) -> *mut udev = udev;
    fn udev_unref(udev: *mut udev) -> *mut udev = NULL.cast();

    fn udev_list_entry_get_next(entry: *mut udev_list_entry) -> *mut udev_list_entry = NULL.cast();
    fn udev_list_entry_get_name(entry: *mut udev_list_entry) -> *const c_char = NULL.cast();
    fn udev_list_entry_get_value(entry: *mut udev_list_entry) -> *const c_char = NULL.cast();

    fn udev_device_ref(device: *mut udev_device) -> *mut udev_device = device;
    fn udev_device_unref(device: *mut udev_device) -> *mut udev_device = NULL.cast();
    fn udev_device_new_from_syspath(udev: *mut udev, syspath: *const c_char) -> *mut udev_device = NULL.cast();
    fn udev_device_get_syspath(device: *mut udev_device) -> *const c_char = NULL.cast();
    fn udev_device_get_devnode(device: *mut udev_device) -> *const c_char = NULL.cast();
    fn udev_device_get_properties_list_entry(device: *mut udev_device) -> *mut udev_list_entry = NULL.cast();
    fn udev_device_get_property_value(device: *mut udev_device, key: *const c_char) -> *const c_char = NULL.cast();
    fn udev_device_get_action(device: *mut udev_device) -> *const c_char = NULL.cast();

    fn udev_monitor_new_from_netlink(udev: *mut udev, name: *const c_char) -> *mut udev_monitor = NULL.cast();
    fn udev_monitor_unref(monitor: *mut udev_monitor) -> *mut udev_monitor = NULL.cast();
    fn udev_monitor_enable_receiving(monitor: *mut udev_monitor) -> c_int = -libc::ENOSYS;
    fn udev_monitor_get_fd(monitor: *mut udev_monitor) -> c_int = -libc::ENOSYS;
    fn udev_monitor_receive_device(monitor: *mut udev_monitor) -> *mut udev_device = NULL.cast();
    fn udev_monitor_filter_add_match_subsystem_devtype(monitor: *mut udev_monitor, subsystem: *const c_char, devtype: *const c_char) -> c_int = -libc::ENOSYS;

    fn udev_enumerate_new(udev: *mut udev) -> *mut udev_enumerate = NULL.cast();
    fn udev_enumerate_unref(enumerate: *mut udev_enumerate) -> *mut udev_enumerate = NULL.cast();
    fn udev_enumerate_add_match_subsystem(enumerate: *mut udev_enumerate, subsystem: *const c_char) -> c_int = -libc::ENOSYS;
    fn udev_enumerate_add_match_property(enumerate: *mut udev_enumerate, property: *const c_char, value: *const c_char) -> c_int = -libc::ENOSYS;
    fn udev_enumerate_scan_devices(enumerate: *mut udev_enumerate) -> c_int = -libc::ENOSYS;
    fn udev_enumerate_get_list_entry(enumerate: *mut udev_enumerate) -> *mut udev_list_entry = NULL.cast();
}
