//! Wasm commands, read straight from the bytes a guest left in its command buffer (`mod_wasm`
//! `take_commands`; format: `tools/modsdk-rs/src/abi.rs`) into the engine's own types with serde,
//! with no JSON in between. A tag byte (0 unit, 1 false, 2 true, 3 i64, 4 f64, 5 string, 6 list,
//! 7 map), little-endian numbers, u32 lengths; map keys untagged strings.
//!
//! A whole f64 is offered as an integer (floats take integers too), so the SDK can write every
//! number as an f64 and integer fields (`player`, `count`, `winners`) still read it.
use serde::de::{self, DeserializeOwned, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::de::value::Error;

const MAX_DEPTH: u8 = 32;

struct Wire<'de> { b: &'de [u8], depth: u8 }
impl<'de> Wire<'de> {
    fn take(&mut self, n: usize) -> Result<&'de [u8], Error> {
        let (a, rest) = self.b.split_at_checked(n).ok_or_else(|| de::Error::custom("command cut short"))?;
        self.b = rest;
        Ok(a)
    }
    fn len(&mut self) -> Result<usize, Error> { Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize) }
    fn text(&mut self) -> Result<&'de str, Error> {
        let n = self.len()?;
        std::str::from_utf8(self.take(n)?).map_err(|_| de::Error::custom("text is not UTF-8"))
    }
    fn deeper(&mut self) -> Result<(), Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH { return Err(de::Error::custom("command nested too deeply")); }
        Ok(())
    }
}
impl<'de> Deserializer<'de> for &mut Wire<'de> {
    type Error = Error;
    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        match self.take(1)?[0] {
            0 => v.visit_unit(),
            1 => v.visit_bool(false),
            2 => v.visit_bool(true),
            3 => v.visit_i64(i64::from_le_bytes(self.take(8)?.try_into().unwrap())),
            4 => {
                let f = f64::from_le_bytes(self.take(8)?.try_into().unwrap());
                if f.fract() == 0.0 && f.abs() < 9e15 { v.visit_i64(f as i64) } else { v.visit_f64(f) }
            }
            5 => v.visit_borrowed_str(self.text()?),
            6 => { let n = self.len()?; self.deeper()?; let r = v.visit_seq(Items { w: &mut *self, left: n })?; self.depth -= 1; Ok(r) }
            7 => { let n = self.len()?; self.deeper()?; let r = v.visit_map(Items { w: &mut *self, left: n })?; self.depth -= 1; Ok(r) }
            t => Err(de::Error::custom(format!("unknown tag {t}"))),
        }
    }
    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, Error> {
        if self.b.first() == Some(&0) { self.b = &self.b[1..]; v.visit_none() } else { v.visit_some(self) }
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct
        newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}
/// A list's items, or a map's entries (its keys untagged strings).
struct Items<'a, 'de> { w: &'a mut Wire<'de>, left: usize }
impl<'de> SeqAccess<'de> for Items<'_, 'de> {
    type Error = Error;
    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, Error> {
        if self.left == 0 { return Ok(None); }
        self.left -= 1;
        seed.deserialize(&mut *self.w).map(Some)
    }
    fn size_hint(&self) -> Option<usize> { Some(self.left) }
}
impl<'de> MapAccess<'de> for Items<'_, 'de> {
    type Error = Error;
    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, Error> {
        if self.left == 0 { return Ok(None); }
        self.left -= 1;
        let key = self.w.text()?;
        seed.deserialize(de::value::BorrowedStrDeserializer::new(key)).map(Some)
    }
    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, Error> { seed.deserialize(&mut *self.w) }
    fn size_hint(&self) -> Option<usize> { Some(self.left) }
}

/// Every command in `bytes`, in order; at most `max`.
pub fn commands<T: DeserializeOwned>(bytes: &[u8], max: usize) -> Result<Vec<T>, String> {
    let mut w = Wire { b: bytes, depth: 0 };
    let mut out = Vec::new();
    while !w.b.is_empty() {
        if out.len() == max { return Err(format!("At most {max} commands per callback")); }
        if w.b[0] != 7 { return Err("A command is a map".into()); }
        out.push(T::deserialize(&mut w).map_err(|e| format!("Unreadable command: {e}"))?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::commands;
    use crate::mod_wasm::test_guest::{cmd, V};
    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
    enum C { Cash { amount: f64, #[serde(default)] player: Option<u8> }, EndMatch { winners: Vec<u8> }, Popup { title: String, #[serde(default)] at: Option<[f32; 2]> } }
    #[test]
    fn mod_wire_reads_commands_into_engine_types() {
        let mut b = cmd("cash", vec![("amount", V::F(12.5)), ("player", V::F(1.0))]);
        b.extend(cmd("end_match", vec![("winners", V::L(vec![V::F(0.0), V::I(2)]))]));
        b.extend(cmd("popup", vec![("title", V::S("hi")), ("at", V::L(vec![V::F(1.5), V::F(-2.0)]))]));
        let got: Vec<C> = commands(&b, 512).unwrap();
        assert_eq!(got, [C::Cash { amount: 12.5, player: Some(1) }, C::EndMatch { winners: vec![0, 2] }, C::Popup { title: "hi".into(), at: Some([1.5, -2.0]) }]);
        // A fraction isn't an integer; unknown fields, cut-off bytes and too many are refused.
        assert!(commands::<C>(&cmd("cash", vec![("amount", V::F(1.0)), ("player", V::F(1.5))]), 512).is_err());
        assert!(commands::<C>(&cmd("cash", vec![("amount", V::F(1.0)), ("nope", V::I(1))]), 512).is_err());
        assert!(commands::<C>(&b[..b.len() - 1], 512).is_err());
        assert_eq!(commands::<C>(&b, 2).unwrap_err(), "At most 2 commands per callback");
        assert!(commands::<C>(&[3, 0, 0, 0, 0, 0, 0, 0, 0], 512).is_err());
        // Nesting is bounded.
        let mut deep = V::I(0);
        for _ in 0..40 { deep = V::L(vec![deep]); }
        assert!(commands::<C>(&cmd("cash", vec![("amount", deep)]), 512).is_err());
    }
}
