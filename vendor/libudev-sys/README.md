# libudev-sys (RustTD6's stand-in)

Same names and types as [libudev-sys 0.1.4](https://github.com/dcuddeback/libudev-sys) (MIT, David Cuddeback), for the
functions that gilrs (controllers) calls. The original links to libudev: everyone who builds the game needs its headers,
and the game doesn't start on a system without the library. This one opens `libudev.so.1` when it is first needed.
Without it `udev_new` returns null, gilrs reports an error, and the game runs without controllers.
