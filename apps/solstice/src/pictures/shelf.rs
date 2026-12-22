//! Which pictures are ready, and which ones leave when memory runs short.

use solstice_domain::geometry::Size;
use solstice_domain::ids::WindowId;
use solstice_domain::time::{MINUTE, Timestamp};
use solstice_ui::scene::TextureId;
use solstice_views::{ImageKey, Picture};
use std::collections::{HashMap, HashSet};

/// What failed is worth another try: the network may be back.
const PATIENCE: i64 = 10 * MINUTE;

#[derive(Debug)]
enum Place {
    /// On its way.
    Expected,
    Missing {
        since: Timestamp,
    },
    Shown {
        picture: Picture,
        bytes: usize,
        /// Larger is more recent.
        used: u64,
    },
}

/// Pictures by key, within a budget of memory. What a window shows never leaves.
#[derive(Debug)]
pub(super) struct Shelf {
    places: HashMap<ImageKey, Place>,
    /// Asked by a view for the first time.
    wanted: Vec<ImageKey>,
    /// What the view being built looked at, then what each window shows.
    looks: HashSet<ImageKey>,
    on_screen: HashMap<WindowId, HashSet<ImageKey>>,
    budget: usize,
    used: usize,
    clock: u64,
    last_texture: u64,
}

impl Shelf {
    /// `budget` is in bytes of pixels.
    pub(super) fn new(budget: usize) -> Self {
        Self {
            places: HashMap::new(),
            wanted: Vec::new(),
            looks: HashSet::new(),
            on_screen: HashMap::new(),
            budget,
            used: 0,
            clock: 0,
            last_texture: 0,
        }
    }

    /// The picture if it is ready. Otherwise it becomes wanted.
    pub(super) fn look(&mut self, key: &ImageKey) -> Option<Picture> {
        self.clock += 1;
        if !self.looks.contains(key) {
            self.looks.insert(key.clone());
        }
        match self.places.get_mut(key) {
            Some(Place::Shown { picture, used, .. }) => {
                *used = self.clock;
                Some(*picture)
            }
            Some(_) => None,
            None => {
                self.places.insert(key.clone(), Place::Expected);
                self.wanted.push(key.clone());
                None
            }
        }
    }

    /// The view of a window is complete: it shows everything looked at since the last call.
    pub(super) fn drawn(&mut self, window: WindowId) {
        let looks = std::mem::take(&mut self.looks);
        self.on_screen.insert(window, looks);
    }

    pub(super) fn window_closed(&mut self, window: WindowId) {
        self.on_screen.remove(&window);
    }

    pub(super) fn take_wanted(&mut self) -> Vec<ImageKey> {
        std::mem::take(&mut self.wanted)
    }

    /// Puts a picture on the shelf. Returns the name of its texture, and those of the textures
    /// that must leave to make room.
    pub(super) fn put(
        &mut self,
        key: &ImageKey,
        size: Size,
        bytes: usize,
    ) -> (TextureId, Vec<TextureId>) {
        let replaced = self.remove(key);
        self.last_texture += 1;
        self.clock += 1;
        let texture = TextureId::Image(self.last_texture);
        let place = Place::Shown {
            picture: Picture { texture, size },
            bytes,
            used: self.clock,
        };
        self.places.insert(key.clone(), place);
        self.used += bytes;
        let mut leaving: Vec<_> = replaced.into_iter().collect();
        leaving.extend(self.make_room(key));
        (texture, leaving)
    }

    pub(super) fn give_up(&mut self, key: ImageKey, now: Timestamp) {
        self.places.insert(key, Place::Missing { since: now });
    }

    /// Lets views ask again for what was missing for a while. Returns whether there was any.
    pub(super) fn try_again(&mut self, now: Timestamp) -> bool {
        let before = self.places.len();
        self.places.retain(
            |_, place| !matches!(place, Place::Missing { since } if now.since(*since) >= PATIENCE),
        );
        self.places.len() < before
    }

    /// Every texture is gone, with the graphics device: views have to ask again.
    pub(super) fn clear(&mut self) {
        self.places.clear();
        self.wanted.clear();
        self.used = 0;
    }

    fn remove(&mut self, key: &ImageKey) -> Option<TextureId> {
        match self.places.remove(key) {
            Some(Place::Shown { picture, bytes, .. }) => {
                self.used -= bytes;
                Some(picture.texture)
            }
            _ => None,
        }
    }

    /// The pictures used the longest time ago leave first, except `newcomer`.
    fn make_room(&mut self, newcomer: &ImageKey) -> Vec<TextureId> {
        if self.used <= self.budget {
            return Vec::new();
        }
        let is_shown = |key: &ImageKey| self.on_screen.values().any(|keys| keys.contains(key));
        let mut idle: Vec<_> = self
            .places
            .iter()
            .filter(|(key, _)| *key != newcomer && !is_shown(key))
            .filter_map(|(key, place)| match place {
                Place::Shown { used, .. } => Some((*used, key.clone())),
                _ => None,
            })
            .collect();
        idle.sort_unstable();
        let mut leaving = Vec::new();
        for (_, key) in idle {
            if self.used <= self.budget {
                break;
            }
            leaving.extend(self.remove(&key));
        }
        leaving
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const WINDOW: WindowId = WindowId(1);
    const NOW: Timestamp = Timestamp(0);
    const SIZE: Size = Size::new(1.0, 1.0);

    fn icon(name: u8) -> ImageKey {
        ImageKey::Favicon(name.to_string())
    }

    #[test]
    fn a_picture_is_asked_for_once_until_it_arrives() {
        let mut shelf = Shelf::new(100);
        assert_eq!(shelf.look(&icon(1)), None);
        assert_eq!(shelf.look(&icon(1)), None);
        assert_eq!(shelf.take_wanted(), [icon(1)]);
        let (texture, _) = shelf.put(&icon(1), SIZE, 10);
        assert_eq!(shelf.look(&icon(1)).unwrap().texture, texture);
        assert!(shelf.take_wanted().is_empty());
    }

    #[test]
    fn the_picture_used_the_longest_time_ago_leaves_first() {
        let mut shelf = Shelf::new(20);
        let (first, _) = shelf.put(&icon(1), SIZE, 10);
        let (second, _) = shelf.put(&icon(2), SIZE, 10);
        shelf.look(&icon(1));
        let (_, leaving) = shelf.put(&icon(3), SIZE, 10);
        assert_eq!(leaving, [second]);
        assert_eq!(shelf.look(&icon(1)).unwrap().texture, first);
        assert_eq!(shelf.look(&icon(2)), None);
    }

    #[test]
    fn what_a_window_shows_never_leaves() {
        let mut shelf = Shelf::new(10);
        shelf.put(&icon(1), SIZE, 10);
        shelf.look(&icon(1));
        shelf.drawn(WINDOW);
        let (_, leaving) = shelf.put(&icon(2), SIZE, 10);
        assert!(leaving.is_empty());
        shelf.window_closed(WINDOW);
        let (_, leaving) = shelf.put(&icon(3), SIZE, 10);
        assert_eq!(leaving.len(), 2);
    }

    #[test]
    fn what_could_not_be_loaded_is_tried_again_later() {
        let mut shelf = Shelf::new(10);
        shelf.look(&icon(1));
        shelf.take_wanted();
        shelf.give_up(icon(1), NOW);
        shelf.look(&icon(1));
        assert!(shelf.take_wanted().is_empty());
        assert!(!shelf.try_again(NOW.plus(PATIENCE - 1)));
        assert!(shelf.try_again(NOW.plus(PATIENCE)));
        shelf.look(&icon(1));
        assert_eq!(shelf.take_wanted(), [icon(1)]);
    }

    #[test]
    fn a_new_version_replaces_the_old_one() {
        let mut shelf = Shelf::new(100);
        let (old, _) = shelf.put(&icon(1), SIZE, 10);
        let (_, leaving) = shelf.put(&icon(1), SIZE, 20);
        assert_eq!(leaving, [old]);
    }

    proptest! {
        #[test]
        fn memory_stays_within_the_budget_when_nothing_is_on_screen(
            sizes in proptest::collection::vec((0_u8..12, 1_usize..40), 1..60),
        ) {
            let mut shelf = Shelf::new(100);
            let mut alive = HashSet::new();
            for (name, bytes) in sizes {
                let (texture, leaving) = shelf.put(&icon(name), SIZE, bytes);
                alive.insert(texture);
                for texture in leaving {
                    prop_assert!(alive.remove(&texture));
                }
                prop_assert!(shelf.used <= 100);
                let shown = (0..12).filter(|name| shelf.look(&icon(*name)).is_some()).count();
                prop_assert_eq!(shown, alive.len());
                shelf.take_wanted();
                shelf.places.retain(|_, place| matches!(place, Place::Shown { .. }));
            }
        }
    }
}
