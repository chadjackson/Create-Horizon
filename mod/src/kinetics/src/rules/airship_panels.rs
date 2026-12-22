//! Value panels on a flying ship: the two small messages that carry them, and the checks the server makes.
//!
//! A flying ship's real blocks sit in its storage plot near the world border, which no client has loaded, and the
//! client draws the ship from a copy of its structure that carries no block entity data. So:
//!
//! - **The panels' numbers** go from the server to the players near the ship ([`NEWS_CHANNEL`], [`encode_news`]): for
//!   each of the ship's blocks that has value boxes, the numbers its boxes keep (`ScrollValue`, or a box's own key),
//!   read from its block entity in the plot. The client shows the panel the crosshair is on from them, as in the world.
//! - **A player's setting** goes from the client to the server ([`CHANNEL`], [`ShipPanelMessage`]): the ship (its
//!   anchor), the block (its cell in the ship's own frame), which of its boxes and on which face, and the board's
//!   answer, exactly what Create's `ValueSettingsPacket` carries for a block in the world. The server checks it
//!   ([`within_reach`], the box exists on that face, the value is clamped to the box's range by the board's rules) and
//!   writes it into the block in the plot, as a world panel is written.
//!
//! The glue is `machines/airship/panels.rs`.

use crate::Pos;

/// Client to server: a setting of a panel on a ship.
pub const CHANNEL: &str = "simulated:ship_panel";
/// Server to client: the numbers of a ship's panels.
pub const NEWS_CHANNEL: &str = "simulated:ship_panels";
/// The most blocks with panels one ship's news carries.
pub const MAX_CELLS: usize = 1024;
/// The most numbers one block's news carries (a block has at most a few boxes).
pub const MAX_KEYS: usize = 8;
/// The longest key name carried.
pub const MAX_KEY_LEN: usize = 32;
/// `assumed`: how far past a world box's reach (the eye to the block's middle) a ship's box may be, for the ship's
/// own motion between the client's frame and the server's tick.
pub const SHIP_SLACK: f64 = 1.0;

/// What a client says about a panel on a ship: `Short` is a click let go at once (nothing for a number's box), `Set`
/// the board's answer (`row`, `value`), as `rules::value_box_input::Message` for a world block. `side` is
/// `Direction.get3DDataValue` (down, up, north, south, west, east), in the ship's own frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipPanelMessage {
    Short { anchor: Pos, local: Pos, net_id: u8, side: u8 },
    Set { anchor: Pos, local: Pos, net_id: u8, side: u8, row: i32, value: i32 },
}

impl ShipPanelMessage {
    pub fn anchor(&self) -> Pos {
        match *self {
            ShipPanelMessage::Short { anchor, .. } | ShipPanelMessage::Set { anchor, .. } => anchor,
        }
    }

    pub fn local(&self) -> Pos {
        match *self {
            ShipPanelMessage::Short { local, .. } | ShipPanelMessage::Set { local, .. } => local,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let (tag, anchor, local, net_id, side, row, value) = match *self {
            ShipPanelMessage::Short { anchor, local, net_id, side } => (0u8, anchor, local, net_id, side, 0, 0),
            ShipPanelMessage::Set { anchor, local, net_id, side, row, value } => (1u8, anchor, local, net_id, side, row, value),
        };
        let mut out = vec![tag, net_id, side];
        for number in [anchor[0], anchor[1], anchor[2], local[0], local[1], local[2], row, value] {
            out.extend(number.to_be_bytes());
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != 3 + 8 * 4 {
            return None;
        }
        let number = |i: usize| i32::from_be_bytes(bytes[3 + i * 4..7 + i * 4].try_into().expect("four bytes"));
        let (net_id, side) = (bytes[1], bytes[2]);
        if side > 5 {
            return None;
        }
        let anchor = [number(0), number(1), number(2)];
        let local = [number(3), number(4), number(5)];
        match bytes[0] {
            0 => Some(ShipPanelMessage::Short { anchor, local, net_id, side }),
            1 => Some(ShipPanelMessage::Set { anchor, local, net_id, side, row: number(6), value: number(7) }),
            _ => None,
        }
    }
}

/// One block's panel numbers: its cell in the ship's frame and each key with its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellPanels {
    pub local: Pos,
    pub values: Vec<(String, i32)>,
}

fn put_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// A ship's panel numbers, by its anchor. Past the caps, the rest is left out.
pub fn encode_news(anchor: Pos, cells: &[CellPanels]) -> Vec<u8> {
    let cells = &cells[..cells.len().min(MAX_CELLS)];
    let mut out = Vec::with_capacity(14 + cells.len() * 32);
    for v in anchor {
        put_i32(&mut out, v);
    }
    out.extend_from_slice(&(cells.len() as u16).to_le_bytes());
    for cell in cells {
        for v in cell.local {
            put_i32(&mut out, v);
        }
        let values: Vec<&(String, i32)> =
            cell.values.iter().filter(|(k, _)| !k.is_empty() && k.len() <= MAX_KEY_LEN).take(MAX_KEYS).collect();
        out.push(values.len() as u8);
        for (key, value) in values {
            out.push(key.len() as u8);
            out.extend_from_slice(key.as_bytes());
            put_i32(&mut out, *value);
        }
    }
    out
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(n)?;
        let out = self.data.get(self.at..end)?;
        self.at = end;
        Some(out)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn pos(&mut self) -> Option<Pos> {
        Some([self.i32()?, self.i32()?, self.i32()?])
    }
}

pub fn decode_news(data: &[u8]) -> Option<(Pos, Vec<CellPanels>)> {
    let mut r = Reader { data, at: 0 };
    let anchor = r.pos()?;
    let n = usize::from(r.u16()?);
    if n > MAX_CELLS {
        return None;
    }
    let mut cells = Vec::with_capacity(n);
    for _ in 0..n {
        let local = r.pos()?;
        let k = usize::from(r.u8()?);
        if k > MAX_KEYS {
            return None;
        }
        let mut values = Vec::with_capacity(k);
        for _ in 0..k {
            let len = usize::from(r.u8()?);
            if len == 0 || len > MAX_KEY_LEN {
                return None;
            }
            let key = std::str::from_utf8(r.take(len)?).ok()?.to_owned();
            values.push((key, r.i32()?));
        }
        cells.push(CellPanels { local, values });
    }
    (r.at == data.len()).then_some((anchor, cells))
}

/// Whether a player whose eye is at `eye` may set a box on the ship's block whose middle is at `centre` (world): within
/// `reach` (a world box's) and [`SHIP_SLACK`]. Not finite is never near.
pub fn within_reach(eye: [f64; 3], centre: [f64; 3], reach: f64) -> bool {
    let d2: f64 = (0..3).map(|i| (eye[i] - centre[i]).powi(2)).sum();
    d2.is_finite() && d2.sqrt() <= reach + SHIP_SLACK
}

/// The point a ray hit on a ship's block, in that block's own frame (0 to 1 across it): `point` is in the ship's frame,
/// where the block `local` spans `local` to `local + 1`.
pub fn in_block(point: [f64; 3], local: Pos) -> [f64; 3] {
    [0, 1, 2].map(|i| point[i] - f64::from(local[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_survives_the_wire() {
        let set = ShipPanelMessage::Set { anchor: [29_000_100, -60, 7], local: [-2, 3, 1], net_id: 0, side: 3, row: 0, value: 120 };
        assert_eq!(ShipPanelMessage::decode(&set.encode()), Some(set));
        assert_eq!(set.anchor(), [29_000_100, -60, 7]);
        assert_eq!(set.local(), [-2, 3, 1]);
        let short = ShipPanelMessage::Short { anchor: [1, 2, 3], local: [0, 0, 0], net_id: 1, side: 5 };
        assert_eq!(ShipPanelMessage::decode(&short.encode()), Some(short));
        assert_eq!(ShipPanelMessage::decode(&[]), None);
        assert_eq!(ShipPanelMessage::decode(&set.encode()[..20]), None);
        let mut bad = set.encode();
        bad[2] = 6;
        assert_eq!(ShipPanelMessage::decode(&bad), None);
        let mut bad = set.encode();
        bad[0] = 2;
        assert_eq!(ShipPanelMessage::decode(&bad), None);
    }

    #[test]
    fn a_ships_numbers_survive_the_wire() {
        let cells = vec![
            CellPanels { local: [0, 1, 0], values: vec![("ScrollValue".into(), 120)] },
            CellPanels { local: [2, 1, -1], values: vec![("MaxAngle".into(), 45), ("ScrollValue".into(), 45)] },
            CellPanels { local: [3, 0, 0], values: vec![] },
        ];
        let bytes = encode_news([5, 70, -9], &cells);
        assert_eq!(decode_news(&bytes), Some(([5, 70, -9], cells)));
        assert_eq!(decode_news(&bytes[..bytes.len() - 1]), None);
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(decode_news(&longer), None);
    }

    #[test]
    fn keys_past_the_caps_are_left_out() {
        let long = "K".repeat(MAX_KEY_LEN + 1);
        let mut values = vec![(long, 1), (String::new(), 2)];
        values.extend((0..12).map(|i| (format!("k{i}"), i)));
        let (_, back) = decode_news(&encode_news([0; 3], &[CellPanels { local: [0; 3], values }])).expect("decodes");
        assert_eq!(back[0].values.len(), MAX_KEYS);
        assert_eq!(back[0].values[0], ("k0".to_owned(), 0));
    }

    #[test]
    fn a_ship_box_is_in_reach_a_little_past_a_world_box() {
        let eye = [0.0, 65.62, 0.0];
        assert!(within_reach(eye, [4.0, 65.5, 3.0], 6.5));
        assert!(within_reach(eye, [7.4, 65.62, 0.0], 6.5));
        assert!(!within_reach(eye, [7.6, 65.62, 0.0], 6.5));
        assert!(!within_reach(eye, [f64::NAN, 0.0, 0.0], 6.5));
    }

    #[test]
    fn a_hit_is_measured_from_its_blocks_corner() {
        assert_eq!(in_block([2.5, -0.25, 1.0], [2, -1, 0]), [0.5, 0.75, 1.0]);
    }
}
