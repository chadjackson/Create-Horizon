//! Vanilla's map colours (`MapColor.col` by `MapColor.id`), which the schematic hologram paints its blocks in.

/// Checked against Horizon's own table (`horizon_items::blocks::MAP_COLORS`, 11cd443).
const COLOURS: [u32; 62] = [
    0, 8368696, 16247203, 13092807, 16711680, 10526975, 10987431, 31744, 16777215, 10791096,
    9923917, 7368816, 4210943, 9402184, 16776437, 14188339, 11685080, 6724056, 15066419, 8375321,
    15892389, 5000268, 10066329, 5013401, 8339378, 3361970, 6704179, 6717235, 10040115, 1644825,
    16445005, 6085589, 4882687, 55610, 8476209, 7340544, 13742497, 10441252, 9787244, 7367818,
    12223780, 6780213, 10505550, 3746083, 8874850, 5725276, 8014168, 4996700, 4993571, 5001770,
    9321518, 2430480, 12398641, 9715553, 6035741, 1474182, 3837580, 5647422, 1356933, 6579300,
    14200723, 8365974,
];

/// The colour of `id` as `0xRRGGBB`; none for `MapColor.NONE` (glass, air) and an unknown id.
pub fn rgb(id: u8) -> Option<u32> {
    COLOURS.get(usize::from(id)).copied().filter(|_| id != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_its_vanilla_colour() {
        assert_eq!(rgb(1), Some(0x7F_B238)); // GRASS
        assert_eq!(rgb(11), Some(0x70_7070)); // STONE
        assert_eq!(rgb(61), Some(0x7F_A796)); // GLOW_LICHEN
    }

    #[test]
    fn no_colour_and_an_unknown_id_have_none() {
        assert_eq!(rgb(0), None);
        assert_eq!(rgb(62), None);
    }
}
