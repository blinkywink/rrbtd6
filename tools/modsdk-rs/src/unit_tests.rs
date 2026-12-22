//! The SDK's pure parts, run natively (`cargo test --manifest-path tools/modsdk-rs/Cargo.toml`):
//! no host call is made, so these need no game. What goes to the game is checked byte for byte
//! against the wire format the engine reads (`renderer/src/mod_wire.rs`: tag 1/2 bool, 3 i64,
//! 4 f64, 5 text, 6 list, 7 map, 8 record; little-endian; u32 lengths and counts).
extern crate std;
use std::string::String;

/// The command buffer is one static: tests that write it take this first.
pub(crate) static BUFFER: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn take<'a>(b: &mut &'a [u8], n: usize) -> &'a [u8] { let (a, r) = b.split_at(n); *b = r; a }
fn u16_at(b: &mut &[u8]) -> u16 { u16::from_le_bytes(take(b, 2).try_into().unwrap()) }
fn u32_at(b: &mut &[u8]) -> u32 { u32::from_le_bytes(take(b, 4).try_into().unwrap()) }

#[test]
fn sqrt_is_within_one_ulp_and_handles_the_edges() {
    let ulps = |a: f64, b: f64| (a.to_bits() as i64 - b.to_bits() as i64).unsigned_abs();
    let mut x = 1e-320f64;
    while x < 1e308 {
        for v in [x, x * 1.37, x * 2.9] {
            assert!(ulps(super::sqrt(v), v.sqrt()) <= 1, "sqrt({v:e}) = {} not {}", super::sqrt(v), v.sqrt());
        }
        x *= 7.3;
    }
    for v in [1.0, 4.0, 9.0, 2.0, 0.25, f64::MIN_POSITIVE, f64::MAX, 5e-324] {
        assert!(ulps(super::sqrt(v), v.sqrt()) <= 1, "sqrt({v:e})");
    }
    assert_eq!(super::sqrt(0.0).to_bits(), 0.0f64.to_bits());
    assert_eq!(super::sqrt(f64::INFINITY), f64::INFINITY);
    assert!(super::sqrt(-1.0).is_nan() && super::sqrt(f64::NAN).is_nan() && super::sqrt(f64::NEG_INFINITY).is_nan());
}

#[test]
fn text_formats_into_its_buffer_and_cuts_at_a_character() {
    let t = super::text::<16>(format_args!("round {} of {}", 3, 40));
    assert_eq!((t.as_str(), t.cut()), ("round 3 of 40", false));
    // Exactly full is not cut; one byte more is.
    assert_eq!(super::text::<4>(format_args!("abcd")).cut(), false);
    let t = super::text::<4>(format_args!("abcde"));
    assert_eq!((t.as_str(), t.cut()), ("abcd", true));
    // A two-byte character that doesn't fit whole is left out, not split.
    let t = super::text::<4>(format_args!("abcé"));
    assert_eq!((t.as_str(), t.cut()), ("abc", true));
    let t = super::text::<0>(format_args!("x"));
    assert_eq!((t.as_str(), t.cut()), ("", true));
}

#[test]
fn log_lines_are_cut_to_a_kibibyte_at_a_character() {
    assert_eq!(super::log_cut("short"), "short");
    let long = "x".repeat(2000);
    assert_eq!(super::log_cut(&long).len(), 1024);
    // 1023 ASCII bytes and a three-byte character: the character would end past 1024, so it goes.
    let edge = String::from("y").repeat(1023) + "€";
    assert_eq!(super::log_cut(&edge).len(), 1023);
}

#[test]
fn entity_references_keep_kind_and_id_and_refuse_bad_ids() {
    use super::entity::*;
    for (kind, id) in [(BLOON, 1u64), (TOWER, 12345), (PROJECTILE, (1 << 48) - 1)] {
        let r = make(kind, id);
        assert_eq!((super::entity::kind(r), super::entity::id(r)), (kind, id));
        // A reference survives the trip through an f64, as the game hands it over.
        assert_eq!(r as f64 as i64, r);
    }
    assert_eq!(bloon(7), make(BLOON, 7));
    assert_eq!(tower(7), make(TOWER, 7));
    assert_eq!(projectile(7), make(PROJECTILE, 7));
    assert_eq!(make(BLOON, 0), 0, "id 0 is no entity");
    assert_eq!(make(TOWER, 1 << 48), 0, "past 48 bits");
    assert_eq!(super::entity::kind(0), 0);
}

#[test]
fn a_spec_encodes_each_field_type_and_refuses_what_doesnt_fit() {
    let mut s = super::Spec::new(9).num(1, 2.5).int(2, -3).str(3, "ab").nums(4, &[1.0, 2.0]);
    let mut b = s.bytes().expect("fits");
    assert_eq!(take(&mut b, 1), [8]);
    assert_eq!((u16_at(&mut b), u16_at(&mut b)), (9, 4), "spec id, then its field count");
    assert_eq!((u16_at(&mut b), take(&mut b, 1)[0]), (1, 4));
    assert_eq!(f64::from_le_bytes(take(&mut b, 8).try_into().unwrap()), 2.5);
    assert_eq!((u16_at(&mut b), take(&mut b, 1)[0]), (2, 3));
    assert_eq!(i64::from_le_bytes(take(&mut b, 8).try_into().unwrap()), -3);
    assert_eq!((u16_at(&mut b), take(&mut b, 1)[0], u32_at(&mut b)), (3, 5, 2));
    assert_eq!(take(&mut b, 2), b"ab");
    assert_eq!((u16_at(&mut b), take(&mut b, 1)[0], u32_at(&mut b)), (4, 6, 2));
    for v in [1.0, 2.0] {
        assert_eq!(take(&mut b, 1), [4]);
        assert_eq!(f64::from_le_bytes(take(&mut b, 8).try_into().unwrap()), v);
    }
    assert!(b.is_empty());
    // A clone keeps its own bytes.
    let mut copy = s.clone().num(5, 1.0);
    assert_eq!(copy.bytes().unwrap().len(), s.bytes().unwrap().len() + 11);
    // Past 256 bytes: None, not a cut record.
    assert!(super::Spec::new(1).str(1, &"z".repeat(300)).bytes().is_none());
}

/// Commands through the shared buffer: byte lists, number lists, nested lists and the depth cap.
#[test]
fn command_fields_and_nested_values_encode_as_the_engine_reads_them() {
    let _one_at_a_time = BUFFER.lock().unwrap_or_else(|p| p.into_inner());
    unsafe { super::COMMAND_HEADER.len = 0; }
    assert!(super::Op::new(40).u8s(1, &[0, 255]).nums(2, &[0.5]).bool(3, false)
        .value(4, |v| v.ints("ids", &[7, -1]).list("empty").end()).send());
    let mut b = super::queued(0);
    assert_eq!(take(&mut b, 1), [8]);
    assert_eq!((u16_at(&mut b), u16_at(&mut b)), (40, 4));
    assert_eq!((u16_at(&mut b), take(&mut b, 1)[0], u32_at(&mut b)), (1, 6, 2));
    for v in [0i64, 255] {
        assert_eq!(take(&mut b, 1), [3]);
        assert_eq!(i64::from_le_bytes(take(&mut b, 8).try_into().unwrap()), v);
    }
    assert_eq!((u16_at(&mut b), take(&mut b, 1)[0], u32_at(&mut b), take(&mut b, 1)[0]), (2, 6, 1, 4));
    assert_eq!(f64::from_le_bytes(take(&mut b, 8).try_into().unwrap()), 0.5);
    assert_eq!((u16_at(&mut b), take(&mut b, 1)[0]), (3, 1), "false is tag 1, no payload");
    // Field 4: a map of two items, "ids" (a list of two ints) and "empty" (a list of none).
    assert_eq!((u16_at(&mut b), take(&mut b, 1)[0], u32_at(&mut b)), (4, 7, 2));
    assert_eq!(u32_at(&mut b), 3);
    assert_eq!(take(&mut b, 3), b"ids");
    assert_eq!((take(&mut b, 1)[0], u32_at(&mut b)), (6, 2));
    for v in [7i64, -1] {
        assert_eq!(take(&mut b, 1), [3]);
        assert_eq!(i64::from_le_bytes(take(&mut b, 8).try_into().unwrap()), v);
    }
    assert_eq!(u32_at(&mut b), 5);
    assert_eq!(take(&mut b, 5), b"empty");
    assert_eq!((take(&mut b, 1)[0], u32_at(&mut b)), (6, 0));
    assert!(b.is_empty());
    // `end` on the outermost map (nothing left to close) spoils the command: nothing is queued.
    let len = unsafe { super::COMMAND_HEADER.len };
    assert!(!super::Op::new(41).value(1, |v| v.end()).send());
    // Thirty-one maps inside the value's own fill the 32 levels the engine reads; one more is refused.
    let deep = |n: usize| super::Op::new(42).value(1, |v| { let v = (0..n).fold(v, |v, _| v.map("m")); (0..n).fold(v, |v, _| v.end()) }).send();
    assert!(!deep(32));
    assert_eq!(unsafe { super::COMMAND_HEADER.len }, len, "refused commands leave the buffer as it was");
    assert!(deep(31));
    unsafe { super::COMMAND_HEADER.len = 0; }
}
