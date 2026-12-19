//! Entry points for the fuzz targets (`fuzz/`, cargo-fuzz): everything this crate parses that
//! comes from outside the player's own game. Each takes arbitrary bytes and must return without a
//! panic, a hang or an allocation out of proportion to the input; whatever parses is also checked
//! to survive its own round trip. Built only for tests and with the `fuzzing` feature.
use crate::*;

/// A network message's body (after its length prefix), as a peer sends it.
pub fn wire(bytes:&[u8]){
    if let Ok(message)=transport::decode(bytes){
        // A message that decodes encodes again (under MAX_FRAME, or refused) and decodes to the same.
        if let Ok(frame)=transport::encode(&message){
            let again=transport::decode(&frame[4..]).expect("a message encoded here decodes again");
            assert_eq!(serde_json::to_value(&again).ok(),serde_json::to_value(&message).ok());
        }
    }
}

/// A match frame and an input from a peer: decoded, then checked as the host and guests check them.
pub fn frame(bytes:&[u8]){
    if let Ok(frame)=serde_json::from_slice::<Frame>(bytes){
        for input in &frame.actions{let _=input.action.valid();}
    }
    if let Ok(action)=serde_json::from_slice::<Action>(bytes){let _=action.valid();}
    if let Ok(start)=serde_json::from_slice::<MatchStart>(bytes){let _=start.room.valid();}
}

/// What a player pastes or opens: an invite, a short room code or link, a saved rejoin ticket
/// (its invite, its secret).
pub fn invite(bytes:&[u8]){
    let text=String::from_utf8_lossy(bytes);
    if let Ok(invite)=Invite::parse(&text){
        let again=Invite::parse(&invite.encode()).expect("an invite encoded here parses again");
        assert_eq!(again.encode(),invite.encode());
    }
    if let Some(code)=codes::normalize(&text){
        assert_eq!(codes::normalize(&codes::display(&code)).as_deref(),Some(code.as_str()),"a code shown as the game shows it reads back");
        let _=codes::link(&code);
    }
    let _=transport::decode_secret(&text);
    if let Ok(ticket)=serde_json::from_slice::<Ticket>(bytes){let _=Invite::parse(&ticket.invite);let _=transport::decode_secret(&ticket.secret);}
}

/// A room's mods as a host sends them: each package's manifest, files and their checks.
pub fn mods(bytes:&[u8]){
    let _=ModPackage::new(String::from_utf8_lossy(bytes).into_owned());
    if let Ok(packages)=serde_json::from_slice::<Vec<ModPackage>>(bytes){
        let _=mods::validate(&packages);
        let _=mods::mode_ids(&packages);
        for p in &packages{for f in p.files(){let _=mods::asset_path_ok(&f.path);let _=mods::image_path_ok(&f.path);}let _=p.trust_key();}
    }
}

/// A Custom match's rules (a challenge from a room, a code's answer, a preset).
pub fn challenge(bytes:&[u8]){
    if let Ok(c)=serde_json::from_slice::<Challenge>(bytes){
        if c.valid(){let _=c.excludes_hero("Quincy");}
        let again:Challenge=serde_json::from_value(serde_json::to_value(&c).unwrap()).expect("rules saved here read back");
        assert_eq!(again.valid(),c.valid());
    }
    if let Ok(s)=serde_json::from_slice::<Settings>(bytes){let _=s.challenge.as_ref().map(Challenge::valid);}
}

#[cfg(test)]
mod tests{
    use super::*;
    /// The entry points run on a few odd inputs here too, so a break shows without cargo-fuzz.
    #[test]fn the_entry_points_take_odd_inputs(){
        let deep=format!("{}{}","[".repeat(5000),"]".repeat(5000));
        for input in [&b""[..],b"{}",b"null",b"\xff\xfe",deep.as_bytes(),br#"{"Frame":{"number":18446744073709551615,"actions":[]}}"#,
            b"RR1-x-y",b"ABCD-EFGH",br#"{"invite":"RR1-","slot":255,"key":"","secret":"zz"}"#,br#"[{"id":"a","version":"1","digest":"","manifest":"{}"}]"#]{
            wire(input);frame(input);invite(input);mods(input);challenge(input);
        }
    }
}
