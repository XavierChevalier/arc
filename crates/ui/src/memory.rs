//! State that outlives a frame, stored under the identity of the element it belongs to and
//! forgotten when that element disappears.

use crate::element::ElementId;
use crate::fingerprint::FastMap;
use std::any::{Any, TypeId};
use std::fmt;

/// One slot per element and type.
#[derive(Default)]
pub(crate) struct Memory {
    slots: FastMap<(ElementId, TypeId), Box<dyn Any>>,
}

impl Memory {
    pub(crate) fn get<T: 'static>(&self, id: ElementId) -> Option<&T> {
        let slot = self.slots.get(&(id, TypeId::of::<T>()))?;
        slot.downcast_ref()
    }

    pub(crate) fn insert<T: 'static>(&mut self, id: ElementId, value: T) {
        self.slots.insert((id, TypeId::of::<T>()), Box::new(value));
    }

    pub(crate) fn get_mut<T: 'static>(&mut self, id: ElementId) -> Option<&mut T> {
        let slot = self.slots.get_mut(&(id, TypeId::of::<T>()))?;
        slot.downcast_mut()
    }

    pub(crate) fn remove<T: 'static>(&mut self, id: ElementId) {
        self.slots.remove(&(id, TypeId::of::<T>()));
    }

    /// Removes the value and hands it over.
    pub(crate) fn take<T: 'static>(&mut self, id: ElementId) -> Option<T> {
        let slot = self.slots.remove(&(id, TypeId::of::<T>()))?;
        slot.downcast().ok().map(|value| *value)
    }

    /// Forgets the elements that are gone.
    pub(crate) fn retain(&mut self, exists: impl Fn(ElementId) -> bool) {
        self.slots.retain(|(id, _), _| exists(*id));
    }
}

impl fmt::Debug for Memory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Memory")
            .field("slots", &self.slots.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: ElementId = ElementId(7);

    #[test]
    fn slots_of_different_types_do_not_mix() {
        let mut memory = Memory::default();
        memory.insert(ID, 3_u32);
        memory.insert(ID, "three");
        assert_eq!(memory.get::<u32>(ID), Some(&3));
        assert_eq!(memory.get::<&str>(ID), Some(&"three"));
        assert_eq!(memory.get::<u8>(ID), None);
    }

    #[test]
    fn state_disappears_with_its_element() {
        let mut memory = Memory::default();
        memory.insert(ID, 3_u32);
        memory.insert(ElementId(8), 4_u32);
        memory.retain(|id| id == ID);
        assert_eq!(memory.get::<u32>(ID), Some(&3));
        assert_eq!(memory.get::<u32>(ElementId(8)), None);
    }
}
