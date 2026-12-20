#![no_main]
libfuzzer_sys::fuzz_target!(|data: &[u8]| rrbtd6_coop::fuzz::challenge(data));
