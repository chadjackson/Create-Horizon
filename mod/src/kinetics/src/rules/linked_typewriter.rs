//! Simulated's Linked Typewriter (`simulated:linked_typewriter`): "Grants convenient control over many _Redstone
//! Link_ frequencies assigned to its _keys_" (`docs`, its tooltip). A keyboard on a block: each bound key holds a
//! pair of Redstone Link frequencies, which transmit while a player typing on it holds that key down. The game types
//! (items, links, players) stay in `machines/linked_typewriter.rs`; this is the binds table, the client's modes, the
//! messages between client and server and the key names.
//!
//! - Typing is a session like the Lectern Controller's (`lectern_controller::Session`, its range): a click on the
//!   block starts it, another ends it, and so do walking away, a screen opening and the block breaking (`docs`:
//!   "_Toggles_ the Linked Typewriter. _Movement controls_ and any _assigned keys_ are taken over while it's active").
//! - The held keys' transmitters are the Linked Controller's entries (`linked_controller::Server`), with its keepalive
//!   and timeout; they transmit 15 from the typewriter's own position (`assumed`).
//! - Any keyboard key but Escape may be bound (`assumed`: "press _any key_ to bind it"); mouse buttons may not.
//! - At most [`MAX_BINDS`] keys (`assumed`; the mod's advancement asks for 26 or more).

use std::collections::BTreeSet;

pub const BLOCK: &str = "simulated:linked_typewriter";
/// The item's binds (`assumed` id: this port's own component).
pub const COMPONENT: &str = "simulated:typewriter_keys";
/// Client to server and server to client.
pub const CHANNEL: &str = "simulated:linked_typewriter";
/// `assumed`: the most keys one typewriter holds.
pub const MAX_BINDS: usize = 128;
/// `assumed`: a key name's longest form in a message.
pub const MAX_NAME: usize = 64;
/// `assumed`: ticks between the two sneaking clicks that clear every bind (3 s).
pub const CLEAR_WINDOW: i64 = 60;
/// The keys a Linked Controller's six pairs go to, in its order (W, S, A, D, Space, Left Shift).
pub const CONTROLLER_KEYS: [&str; 6] = super::linked_controller::KEYS;

const KEYBOARD: &str = "key.keyboard.";

/// Whether a key may be bound: a keyboard key vanilla names, Escape and unknown keys excepted.
pub fn bindable(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name.starts_with(KEYBOARD)
        && name != "key.keyboard.escape"
        && name != "key.keyboard.unknown"
}

/// What the lines call a key: `key.keyboard.a` is "A", `key.keyboard.left.shift` "Left Shift".
pub fn label(name: &str) -> String {
    let rest = name.strip_prefix(KEYBOARD).unwrap_or(name);
    rest.split('.')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(first) => first.to_uppercase().chain(c).collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ---- the binds ---------------------------------------------------------------------------------------------------

/// The typewriter's keys, each with its frequency pair `F`, in the order they were bound.
#[derive(Clone, Debug, PartialEq)]
pub struct Binds<F> {
    pub keys: Vec<(String, F)>,
}

impl<F> Default for Binds<F> {
    fn default() -> Self {
        Self { keys: Vec::new() }
    }
}

impl<F: Clone> Binds<F> {
    /// Binds `key` to `pair`, replacing what it had. False when the key can't be bound or the table is full.
    pub fn set(&mut self, key: &str, pair: F) -> bool {
        if !bindable(key) {
            return false;
        }
        if let Some(entry) = self.keys.iter_mut().find(|(k, _)| k == key) {
            entry.1 = pair;
            return true;
        }
        if self.keys.len() >= MAX_BINDS {
            return false;
        }
        self.keys.push((key.to_owned(), pair));
        true
    }

    pub fn get(&self, key: &str) -> Option<&F> {
        self.keys.iter().find(|(k, _)| k == key).map(|(_, f)| f)
    }

    /// The key's place in the table (the transmitter entries' slot).
    pub fn index(&self, key: &str) -> Option<usize> {
        self.keys.iter().position(|(k, _)| k == key)
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn clear(&mut self) {
        self.keys.clear();
    }

    pub fn names(&self) -> Vec<String> {
        self.keys.iter().map(|(k, _)| k.clone()).collect()
    }

    /// `docs` ("Binds the _Linked Controller's_ frequencies to the typewriter"): the controller's six pairs, in its
    /// key order, go to W, S, A, D, Space and Left Shift. A pair with neither frequency set is left out.
    pub fn take_controller(&mut self, pairs: &[F; 6], empty: impl Fn(&F) -> bool) -> usize {
        let mut n = 0;
        for (key, pair) in CONTROLLER_KEYS.iter().zip(pairs) {
            if !empty(pair) && self.set(key, pair.clone()) {
                n += 1;
            }
        }
        n
    }
}

// ---- the messages ------------------------------------------------------------------------------------------------

/// Client to server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// Keys of the typewriter at `pos` pressed (a keepalive repeats it) or released.
    Input { pos: [i32; 3], keys: Vec<String>, pressed: bool },
    /// Bind `key` to the Redstone Link at `link` (on the held typewriter item).
    Bind { key: String, link: [i32; 3] },
    /// The player is done with the typewriter at `pos` (a screen opened).
    Stop { pos: [i32; 3] },
}

/// Server to client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// The player now types on the typewriter at `pos`, whose bound keys are `keys`.
    Start { pos: [i32; 3], keys: Vec<String> },
    /// The session ended.
    End,
    /// The player used the typewriter item on the Redstone Link at `link`: bind mode, or out of it. The server sees
    /// the click (a click the control socket makes reaches no client mouse hook), so it is the one that says.
    Bind { link: [i32; 3] },
}

fn put_pos(out: &mut Vec<u8>, pos: [i32; 3]) {
    for v in pos {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn put_names(out: &mut Vec<u8>, names: &[String]) {
    let names: Vec<&String> = names.iter().filter(|n| n.len() <= MAX_NAME).take(MAX_BINDS).collect();
    out.push(names.len() as u8);
    for n in names {
        out.push(n.len() as u8);
        out.extend_from_slice(n.as_bytes());
    }
}

/// A little reader over a message's bytes.
struct Read<'a>(&'a [u8]);

impl Read<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn int(&mut self) -> Option<i32> {
        if self.0.len() < 4 {
            return None;
        }
        let v = i32::from_le_bytes([self.0[0], self.0[1], self.0[2], self.0[3]]);
        self.0 = &self.0[4..];
        Some(v)
    }

    fn pos(&mut self) -> Option<[i32; 3]> {
        Some([self.int()?, self.int()?, self.int()?])
    }

    fn name(&mut self) -> Option<String> {
        let len = usize::from(self.byte()?);
        if len > MAX_NAME || self.0.len() < len {
            return None;
        }
        let s = std::str::from_utf8(&self.0[..len]).ok()?.to_owned();
        self.0 = &self.0[len..];
        Some(s)
    }

    fn names(&mut self) -> Option<Vec<String>> {
        let n = usize::from(self.byte()?);
        if n > MAX_BINDS {
            return None;
        }
        (0..n).map(|_| self.name()).collect()
    }

    fn done(&self) -> bool {
        self.0.is_empty()
    }
}

pub fn encode(message: &Message) -> Vec<u8> {
    let mut out = Vec::new();
    match message {
        Message::Input { pos, keys, pressed } => {
            out.push(0);
            put_pos(&mut out, *pos);
            out.push(u8::from(*pressed));
            put_names(&mut out, keys);
        }
        Message::Bind { key, link } => {
            out.push(1);
            put_pos(&mut out, *link);
            put_names(&mut out, std::slice::from_ref(key));
        }
        Message::Stop { pos } => {
            out.push(2);
            put_pos(&mut out, *pos);
        }
    }
    out
}

pub fn decode(data: &[u8]) -> Option<Message> {
    let mut r = Read(data);
    let message = match r.byte()? {
        0 => {
            let pos = r.pos()?;
            let pressed = match r.byte()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            Message::Input { pos, keys: r.names()?, pressed }
        }
        1 => {
            let link = r.pos()?;
            let mut names = r.names()?;
            if names.len() != 1 || !bindable(&names[0]) {
                return None;
            }
            Message::Bind { key: names.remove(0), link }
        }
        2 => Message::Stop { pos: r.pos()? },
        _ => return None,
    };
    r.done().then_some(message)
}

pub fn encode_reply(reply: &Reply) -> Vec<u8> {
    let mut out = Vec::new();
    match reply {
        Reply::Start { pos, keys } => {
            out.push(1);
            put_pos(&mut out, *pos);
            put_names(&mut out, keys);
        }
        Reply::End => out.push(0),
        Reply::Bind { link } => {
            out.push(2);
            put_pos(&mut out, *link);
        }
    }
    out
}

pub fn decode_reply(data: &[u8]) -> Option<Reply> {
    let mut r = Read(data);
    let reply = match r.byte()? {
        1 => Reply::Start { pos: r.pos()?, keys: r.names()? },
        0 => Reply::End,
        2 => Reply::Bind { link: r.pos()? },
        _ => return None,
    };
    r.done().then_some(reply)
}

// ---- the client ----------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Idle,
    /// Typing on the typewriter at this position.
    Active([i32; 3]),
    /// Waiting for a key to bind to the Redstone Link at this position.
    Bind([i32; 3]),
}

#[derive(Clone, Debug, Default)]
pub struct Client {
    pub mode: Mode,
    /// The typewriter's bound keys, as the server said at the start.
    pub bound: BTreeSet<String>,
    /// Bound keys held down now.
    pub down: BTreeSet<String>,
    /// What the server was last told is pressed.
    pub sent: BTreeSet<String>,
    pub cooldown: u32,
}

impl Client {
    /// The server says typing started (`Reply::Start`).
    pub fn start(&mut self, pos: [i32; 3], keys: Vec<String>) {
        self.mode = Mode::Active(pos);
        self.bound = keys.into_iter().collect();
        self.down.clear();
        self.sent.clear();
        self.cooldown = 0;
    }

    /// Back to idle: what was pressed is released (and, when the client ends it, the server is told).
    fn reset(&mut self, tell: bool) -> Vec<Message> {
        let pos = match self.mode {
            Mode::Active(pos) => Some(pos),
            _ => None,
        };
        self.mode = Mode::Idle;
        self.cooldown = 0;
        self.down.clear();
        self.bound.clear();
        let released: Vec<String> = std::mem::take(&mut self.sent).into_iter().collect();
        let mut out = Vec::new();
        if let Some(pos) = pos {
            if !released.is_empty() {
                out.push(Message::Input { pos, keys: released, pressed: false });
            }
            if tell {
                out.push(Message::Stop { pos });
            }
        }
        out
    }

    /// The server says the session ended (`Reply::End`).
    pub fn end(&mut self) -> Vec<Message> {
        if matches!(self.mode, Mode::Active(_)) { self.reset(false) } else { Vec::new() }
    }

    /// The typewriter item used on a Redstone Link: bind mode, or out of it.
    pub fn toggle_bind(&mut self, link: [i32; 3]) {
        self.mode = match self.mode {
            Mode::Idle => Mode::Bind(link),
            Mode::Bind(_) => Mode::Idle,
            active => active,
        };
    }

    /// A key went down or up. In bind mode the first bindable key pressed is the bind.
    pub fn key(&mut self, name: &str, pressed: bool) -> Vec<Message> {
        match self.mode {
            Mode::Bind(link) => {
                if pressed && bindable(name) {
                    self.mode = Mode::Idle;
                    return vec![Message::Bind { key: name.to_owned(), link }];
                }
                if pressed && name == "key.keyboard.escape" {
                    self.mode = Mode::Idle;
                }
            }
            Mode::Active(_) => {
                if self.bound.contains(name) {
                    if pressed {
                        self.down.insert(name.to_owned());
                    } else {
                        self.down.remove(name);
                    }
                }
            }
            Mode::Idle => {}
        }
        Vec::new()
    }

    /// Whether a press of `key` (`key.keyboard.e`) is the typewriter's alone, so the game must not act on it: while
    /// typing, a key the typewriter has bound (`docs`: "any _assigned keys_ are taken over"); in bind mode, the key
    /// that will be bound (`assumed`: the original's bind mode is described only as "press _any key_"). Escape is
    /// never bindable, so it still opens the pause screen, which ends either.
    pub fn consumes(&self, key: &str) -> bool {
        match self.mode {
            Mode::Active(_) => self.bound.contains(key),
            Mode::Bind(_) => bindable(key),
            Mode::Idle => false,
        }
    }

    /// Whether the movement keys are the typewriter's now.
    pub fn captures_movement(&self) -> bool {
        matches!(self.mode, Mode::Active(_))
    }

    /// Each client tick: `blocked` says a screen is open (the session ends). What to send.
    pub fn tick(&mut self, blocked: bool) -> Vec<Message> {
        let Mode::Active(pos) = self.mode else {
            if blocked && matches!(self.mode, Mode::Bind(_)) {
                self.mode = Mode::Idle;
            }
            return Vec::new();
        };
        if blocked {
            return self.reset(true);
        }
        self.cooldown = self.cooldown.saturating_sub(1);
        let pressed = self.down.clone();
        let new: Vec<String> = pressed.difference(&self.sent).cloned().collect();
        let released: Vec<String> = self.sent.difference(&pressed).cloned().collect();
        let mut out = Vec::new();
        if !released.is_empty() {
            out.push(Message::Input { pos, keys: released, pressed: false });
        }
        if !new.is_empty() {
            out.push(Message::Input { pos, keys: new, pressed: true });
            self.cooldown = super::linked_controller::PACKET_RATE;
        }
        if self.cooldown == 0 && !pressed.is_empty() {
            out.push(Message::Input { pos, keys: pressed.iter().cloned().collect(), pressed: true });
            self.cooldown = super::linked_controller::PACKET_RATE;
        }
        self.sent = pressed;
        out
    }
}

// ---- the sneaking click that clears ----------------------------------------------------------------------------------

/// What a sneaking click with an empty hand does: the first tells the count and asks to confirm, a second within
/// [`CLEAR_WINDOW`] ticks clears (`adapted`: the original's screen has a "delete all" button that asks twice).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SneakClick {
    Ask,
    Clear,
}

pub fn sneak_click(last: Option<i64>, now: i64) -> SneakClick {
    match last {
        Some(at) if now >= at && now - at <= CLEAR_WINDOW => SneakClick::Clear,
        _ => SneakClick::Ask,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_keys_but_escape_may_be_bound() {
        assert!(bindable("key.keyboard.a"));
        assert!(bindable("key.keyboard.left.shift"));
        assert!(!bindable("key.keyboard.escape"));
        assert!(!bindable("key.keyboard.unknown"));
        assert!(!bindable("key.mouse.left"));
        assert!(!bindable(&format!("key.keyboard.{}", "x".repeat(70))));
    }

    #[test]
    fn keys_are_labelled_as_the_lines_name_them() {
        assert_eq!(label("key.keyboard.a"), "A");
        assert_eq!(label("key.keyboard.left.shift"), "Left Shift");
        assert_eq!(label("key.keyboard.space"), "Space");
    }

    #[test]
    fn a_key_is_bound_once_and_rebinding_replaces_it() {
        let mut b: Binds<u8> = Binds::default();
        assert!(b.set("key.keyboard.a", 1));
        assert!(b.set("key.keyboard.b", 2));
        assert!(b.set("key.keyboard.a", 3));
        assert_eq!(b.len(), 2);
        assert_eq!(b.get("key.keyboard.a"), Some(&3));
        assert_eq!(b.index("key.keyboard.b"), Some(1));
        assert!(!b.set("key.mouse.left", 4));
        b.clear();
        assert!(b.is_empty());
    }

    #[test]
    fn the_table_holds_at_most_its_limit() {
        let mut b: Binds<u8> = Binds::default();
        for i in 0..MAX_BINDS {
            assert!(b.set(&format!("key.keyboard.k{i}"), 0));
        }
        assert!(!b.set("key.keyboard.one.more", 0));
        assert!(b.set("key.keyboard.k0", 9), "an old key is still rebound");
    }

    #[test]
    fn a_controller_fills_the_movement_keys() {
        let mut b: Binds<u8> = Binds::default();
        let n = b.take_controller(&[1, 2, 0, 4, 5, 6], |f| *f == 0);
        assert_eq!(n, 5);
        assert_eq!(b.get("key.keyboard.w"), Some(&1));
        assert_eq!(b.get("key.keyboard.a"), None, "an empty pair is left out");
        assert_eq!(b.get("key.keyboard.left.shift"), Some(&6));
    }

    #[test]
    fn messages_round_trip() {
        for m in [
            Message::Input { pos: [1, -2, 3_000_000], keys: vec!["key.keyboard.a".into(), "key.keyboard.f1".into()], pressed: true },
            Message::Input { pos: [0; 3], keys: vec![], pressed: false },
            Message::Bind { key: "key.keyboard.q".into(), link: [-5, 70, 9] },
            Message::Stop { pos: [4, 5, 6] },
        ] {
            assert_eq!(decode(&encode(&m)), Some(m));
        }
        for r in [Reply::Start { pos: [1, 2, 3], keys: vec!["key.keyboard.w".into()] }, Reply::End, Reply::Bind { link: [-1, 64, 7] }] {
            assert_eq!(decode_reply(&encode_reply(&r)), Some(r));
        }
        assert_eq!(decode(&[]), None);
        assert_eq!(decode(&[9]), None);
        assert_eq!(decode(&[2, 0, 0]), None);
        let mut bad = encode(&Message::Stop { pos: [0; 3] });
        bad.push(1);
        assert_eq!(decode(&bad), None, "trailing bytes are refused");
        let mouse = encode(&Message::Bind { key: "key.mouse.left".into(), link: [0; 3] });
        assert_eq!(decode(&mouse), None);
    }

    #[test]
    fn typing_sends_bound_keys_only_with_keepalives() {
        let mut c = Client::default();
        c.start([1, 2, 3], vec!["key.keyboard.w".into()]);
        assert!(c.captures_movement());
        c.key("key.keyboard.x", true);
        assert!(c.tick(false).is_empty(), "an unbound key is not sent");
        c.key("key.keyboard.w", true);
        assert_eq!(c.tick(false), vec![Message::Input { pos: [1, 2, 3], keys: vec!["key.keyboard.w".into()], pressed: true }]);
        let keepalives: usize = (0..10).map(|_| c.tick(false).len()).sum();
        assert_eq!(keepalives, 2);
        c.key("key.keyboard.w", false);
        assert_eq!(c.tick(false), vec![Message::Input { pos: [1, 2, 3], keys: vec!["key.keyboard.w".into()], pressed: false }]);
    }

    #[test]
    fn a_screen_ends_typing_and_tells_the_server() {
        let mut c = Client::default();
        c.start([1, 2, 3], vec!["key.keyboard.e".into()]);
        c.key("key.keyboard.e", true);
        c.tick(false);
        let out = c.tick(true);
        assert_eq!(out, vec![
            Message::Input { pos: [1, 2, 3], keys: vec!["key.keyboard.e".into()], pressed: false },
            Message::Stop { pos: [1, 2, 3] },
        ]);
        assert_eq!(c.mode, Mode::Idle);
        assert!(c.end().is_empty());
    }

    #[test]
    fn the_server_ending_it_releases_without_a_stop() {
        let mut c = Client::default();
        c.start([0; 3], vec!["key.keyboard.a".into()]);
        c.key("key.keyboard.a", true);
        c.tick(false);
        assert_eq!(c.end(), vec![Message::Input { pos: [0; 3], keys: vec!["key.keyboard.a".into()], pressed: false }]);
    }

    #[test]
    fn bind_mode_takes_the_next_keyboard_key() {
        let mut c = Client::default();
        c.toggle_bind([7, 8, 9]);
        assert_eq!(c.mode, Mode::Bind([7, 8, 9]));
        assert!(c.key("key.mouse.right", true).is_empty());
        assert_eq!(c.key("key.keyboard.g", true), vec![Message::Bind { key: "key.keyboard.g".into(), link: [7, 8, 9] }]);
        assert_eq!(c.mode, Mode::Idle);
        c.toggle_bind([0; 3]);
        c.key("key.keyboard.escape", true);
        assert_eq!(c.mode, Mode::Idle, "escape leaves bind mode");
        c.toggle_bind([0; 3]);
        c.toggle_bind([0; 3]);
        assert_eq!(c.mode, Mode::Idle, "a second use leaves it too");
    }

    #[test]
    fn only_the_typewriters_keys_are_taken_from_the_game() {
        let mut c = Client::default();
        assert!(!c.consumes("key.keyboard.e"), "idle: the game keeps every key");
        c.start([1, 2, 3], vec!["key.keyboard.e".into()]);
        assert!(c.consumes("key.keyboard.e"), "a bound key is the typewriter's while typing");
        assert!(!c.consumes("key.keyboard.q"), "an unbound key still acts");
        assert!(!c.consumes("key.keyboard.escape"), "Escape still pauses, which ends typing");
        c.end();
        assert!(!c.consumes("key.keyboard.e"), "after the session E is the game's again");
        c.toggle_bind([0; 3]);
        assert!(c.consumes("key.keyboard.e"), "bind mode: the key pressed is the bind");
        assert!(!c.consumes("key.keyboard.escape"));
        assert!(!c.consumes("key.mouse.left"));
    }

    #[test]
    fn a_second_sneaking_click_soon_after_clears() {
        assert_eq!(sneak_click(None, 100), SneakClick::Ask);
        assert_eq!(sneak_click(Some(100), 150), SneakClick::Clear);
        assert_eq!(sneak_click(Some(100), 161), SneakClick::Ask);
        assert_eq!(sneak_click(Some(200), 100), SneakClick::Ask);
    }
}
