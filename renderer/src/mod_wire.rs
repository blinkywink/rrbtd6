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
    fn u16(&mut self) -> Result<u16, Error> { Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap())) }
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
    /// A unit variant is its name as text (`"look"`), as in JSON; the SDK writes it that way.
    fn deserialize_enum<V: Visitor<'de>>(self, _name: &'static str, _variants: &'static [&'static str], v: V) -> Result<V::Value, Error> {
        if self.b.first() != Some(&5) { return Err(de::Error::custom("an enum is written as its variant's name")); }
        self.b = &self.b[1..];
        v.visit_enum(de::value::BorrowedStrDeserializer::new(self.text()?))
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct
        newtype_struct seq tuple tuple_struct map struct identifier ignored_any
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

#[allow(dead_code)] // from the fork; nothing reads it yet
/// One encoded value (a query spec, say) read into `T`; the bytes must hold exactly it.
pub fn value<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    let mut w = Wire { b: bytes, depth: 0 };
    let v = T::deserialize(&mut w).map_err(|e| e.to_string())?;
    if !w.b.is_empty() { return Err("trailing bytes".into()); }
    Ok(v)
}

/// One spec (`mod_commands::Spec`: an entity query, a look) from a module: the tag 8, its id,
/// its field count, then the fields, as a command; nothing after it.
pub fn spec(bytes: &[u8]) -> Result<crate::mod_commands::Spec, String> {
    let mut w = Wire { b: bytes, depth: 0 };
    let e = |e: Error| e.to_string();
    if w.take(1).map_err(e)?[0] != 8 { return Err("not a spec".into()); }
    let (id, left) = (w.u16().map_err(e)?, w.u16().map_err(e)?);
    let s = crate::mod_commands::build_spec(id, &mut Fields { w: &mut w, left })?;
    if !w.b.is_empty() { return Err("trailing bytes".into()); }
    Ok(s)
}

/// A command's fields on the wire: `count` times a u16 field id, then its value.
struct Fields<'a, 'de> { w: &'a mut Wire<'de>, left: u16 }
impl crate::mod_commands::Source for Fields<'_, '_> {
    fn key(&mut self) -> Result<Option<u16>, String> {
        if self.left == 0 { return Ok(None); }
        self.left -= 1;
        Ok(Some(self.w.u16().map_err(|e| e.to_string())?))
    }
    fn value<T: DeserializeOwned>(&mut self) -> Result<T, String> { T::deserialize(&mut *self.w).map_err(|e| e.to_string()) }
}

/// Every command in a Wasm module's command buffer, in order; at most `max`. Each is the tag 8,
/// its command id (u16), its field count (u16), then the fields (`mod_commands`).
pub fn commands(bytes: &[u8], max: usize) -> Result<Vec<crate::mod_commands::Command>, String> {
    let mut w = Wire { b: bytes, depth: 0 };
    let mut out = Vec::new();
    while !w.b.is_empty() {
        if out.len() == max { return Err(format!("At most {max} commands per callback")); }
        let e = |e: Error| format!("Unreadable command: {e}");
        if w.take(1).map_err(e)?[0] != 8 { return Err("Unreadable command: not a command".into()); }
        let (op, left) = (w.u16().map_err(e)?, w.u16().map_err(e)?);
        out.push(crate::mod_commands::build(op, &mut Fields { w: &mut w, left }).map_err(|m| format!("Unreadable command: {m}"))?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::commands;
    use crate::mod_commands::Command;
    use crate::mod_wasm::test_guest::{cmd, V};
    #[test]
    fn mod_wire_reads_commands_into_engine_types() {
        let mut b = cmd("cash", vec![("amount", V::F(12.5)), ("player", V::F(1.0))]);
        b.extend(cmd("end_match", vec![("winners", V::L(vec![V::F(0.0), V::I(2)]))]));
        b.extend(cmd("ui", vec![("widget", V::M(vec![("id", V::S("p")), ("tree", V::M(vec![("name", V::S("Panel"))]))]))]));
        b.extend(cmd("place_tower", vec![("tower", V::S("DartMonkey")), ("pos", V::L(vec![V::F(1.5), V::F(-2.0)]))]));
        let got = commands(&b, 512).unwrap();
        assert!(matches!(got[0], Command::Cash { amount, player: Some(1) } if amount == 12.5));
        assert!(matches!(&got[1], Command::EndMatch { winners: Some(w), winner: None, losers: None } if w == &[0, 2]));
        assert!(matches!(&got[2], Command::Ui { widget } if widget.id == "p" && widget.tree["name"] == "Panel"));
        assert!(matches!(&got[3], Command::PlaceTower { tower, pos, player: None } if tower == "DartMonkey" && *pos == [1.5, -2.0]));
        // A unit variant is its name (the SDK writes the camera's `mode` that way); a number or an unknown name is refused.
        let cam = |m: V| cmd("camera", vec![("eye", V::L(vec![V::F(0.0), V::F(1.0), V::F(2.0)])), ("mode", m)]);
        assert!(matches!(commands(&cam(V::S("look")), 512).unwrap()[0], Command::Camera { mode: crate::mod_camera::Mode::Look, .. }));
        assert!(commands(&cam(V::S("sideways")), 512).is_err());
        assert!(commands(&cam(V::F(1.0)), 512).is_err());
        // A fraction isn't an integer; unknown or missing fields, cut-off bytes and too many are refused.
        assert!(commands(&cmd("cash", vec![("amount", V::F(1.0)), ("player", V::F(1.5))]), 512).is_err());
        assert!(commands(&cmd("cash", vec![("player", V::I(1))]), 512).unwrap_err().contains("amount is missing"));
        let mut unknown = cmd("cash", vec![("amount", V::F(1.0))]);
        unknown[3] += 1;
        unknown.extend([99, 0, 3]);
        unknown.extend(1i64.to_le_bytes());
        assert!(commands(&unknown, 512).unwrap_err().contains("no field 99"));
        assert!(commands(&b[..b.len() - 1], 512).is_err());
        assert_eq!(commands(&b, 2).unwrap_err(), "At most 2 commands per callback");
        assert!(commands(&[7, 0, 0, 0, 0], 512).is_err());
        // Nesting is bounded.
        let mut deep = V::I(0);
        for _ in 0..40 { deep = V::L(vec![deep]); }
        assert!(commands(&cmd("ui", vec![("widget", deep)]), 512).is_err());
    }
}
