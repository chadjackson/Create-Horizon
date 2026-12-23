//! The airship mods' Ponder scenes (Simulated, Aeronautics and Offroad) in the library beside Create's: their tags and
//! scenes join the catalog, and a scene's file is its storyboard from `rules::ponder_airship` (the port's, written
//! from the mods' texts and structures). The structures (`assets/<ns>/ponder/<path>.nbt`) and the texts are the
//! player's own copy of the mods' jar, in the resource pack `tools/aeronautics_art.py` makes: without it the language
//! has no header for a scene, and the scene isn't listed.

use std::sync::Mutex;

use create_kinetics::rules::goggles::Lang;
use create_kinetics::rules::ponder_airship::{self as rules, TAGS};

use super::archive::{Catalog, Entry, Topic};

/// The last airship scene the player opened: its key, whether its structure was read, its blocks and its rows. For
/// `/createdebug ponder` (a mod's own log never reaches the game's).
static LAST: Mutex<Option<(String, bool, usize, usize)>> = Mutex::new(None);
/// How many airship scenes the last catalog listed.
static LISTED: Mutex<usize> = Mutex::new(0);

/// Adds the mods' tags and the scenes the language has a header for (the player's resource pack is on).
pub fn extend(catalog: &mut Catalog, lang: &Lang<'_>) {
    let stories = rules::stories();
    let mut listed = 0;
    for (index, story) in stories.iter().enumerate() {
        let Some(title) = lang.get(&story.header_key()) else {
            continue;
        };
        listed += 1;
        catalog.scenes.push(Entry {
            title,
            file: String::new(),
            items: story.items.iter().map(|item| (*item).to_owned()).collect(),
            tags: story.tags.iter().map(|tag| (*tag).to_owned()).collect(),
            airship: Some(index),
        });
    }
    for tag in TAGS {
        let Some(title) = lang.get(&tag.title_key()) else {
            continue;
        };
        catalog.tags.push(Topic {
            id: tag.key(),
            icon: tag.icon.to_owned(),
            title,
            description: lang.get(&tag.description_key()).unwrap_or_default(),
            index: true,
            items: tag.items.iter().map(|item| (*item).to_owned()).collect(),
            main_item: None,
        });
    }
    *LISTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = listed;
}

/// The scene file of story `index` (`archive::SceneFile`'s JSON).
pub fn scene_file(index: usize) -> Option<String> {
    rules::stories().get(index).map(rules::Story::scene_json)
}

pub fn loaded(index: usize, read: bool, blocks: usize, rows: usize) {
    let key = rules::stories().get(index).map_or_else(String::new, |story| format!("{}:{}", story.ns, story.key));
    *LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((key, read, blocks, rows));
}

/// `/createdebug ponder`: what the library listed and the last airship scene opened.
pub fn report() -> String {
    let listed = *LISTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let last = match last {
        Some((key, true, blocks, rows)) => format!("last {key} loaded: {blocks} blocks, {rows} rows"),
        Some((key, false, ..)) => format!("last {key} failed: no structure file"),
        None => "no airship scene opened".to_owned(),
    };
    format!("ponder: {listed} airship scenes listed; {last}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compat::serde_json::{self, Value};

    /// Every story's file is JSON the scene player reads, and each of its rows decodes.
    #[test]
    fn every_scene_file_is_read_by_the_scene_player() {
        for story in rules::stories() {
            let json = story.scene_json();
            let value: Value = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{}: {e}\n{json}", story.key));
            assert!(super::super::archive::scene_file_reads(&value), "{}", story.key);
            for row in value["events"].as_array().unwrap() {
                assert!(
                    super::super::archive::row_decodes(row.as_array().unwrap()),
                    "{}: {row} doesn't decode",
                    story.key
                );
            }
        }
    }

    #[test]
    fn a_scene_is_listed_only_when_the_language_has_its_header() {
        let mut catalog = Catalog::empty();
        let lang = Lang::new(
            [
                ("aeronautics.ponder.levitite_blend.header".to_owned(), "Crystallizing".to_owned()),
                ("aeronautics.ponder.tag.levitite_breakable".to_owned(), "Breaks".to_owned()),
            ]
            .into_iter()
            .collect(),
        );
        extend(&mut catalog, &lang);
        assert_eq!(catalog.scenes.len(), 1);
        assert_eq!(catalog.scenes[0].title, "Crystallizing");
        let index = catalog.scenes[0].airship.unwrap();
        assert_eq!(rules::stories()[index].key, "levitite_blend");
        assert_eq!(catalog.tags.len(), 1);
        assert_eq!(catalog.tags[0].id, "aeronautics:levitite_breakable");
        assert!(catalog.for_item("aeronautics:levitite_blend_bucket").is_some());
    }
}
