"""The visible twin of a stored object, beside its hidden form."""
R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/"
def sub(path, old, new, n=1):
    s = open(R + path).read()
    assert s.count(old) == n, (path, s.count(old), old[:90])
    open(R + path, "w").write(s.replace(old, new))
m = "types/object_map.rs"
sub(m, '''//! Each object also remembers its hidden form ([`ObjectMap::hide`]), because a
//! viewer projection hides the same library and hand cards again at every
//! decision. It is dropped by any write to the object, so it is always what
//! hiding the object now would produce, and it is not part of game state either.
''', '''//! Each object also remembers the two forms a viewer projection gives it: hidden
//! ([`ObjectMap::hide`]) and marked visible ([`ObjectMap::mark_visible`]). A
//! projection is made at every decision, mostly of objects that haven't changed
//! since the last one. Any write to the object drops both, so they are always
//! what projecting the object now would produce, and they are not part of game
//! state either.
''')
sub(m, '''/// One stored object and its remembered hidden form.
struct Slot {
    object: GameObject,
    /// What [`visibility::hide_object`] makes of `object`, once asked for.
    /// [`Slot::write`] forgets it, and a copied slot starts without it.
    hidden: OnceLock<Arc<Slot>>,
}

impl Slot {
    fn new(object: GameObject) -> Arc<Self> {
        Arc::new(Self {
            object,
            hidden: OnceLock::new(),
        })
    }

    /// The object of this slot for writing, copying the slot first when it is
    /// shared. Every write to a stored object goes through here.
    #[inline]
    fn write(slot: &mut Arc<Self>) -> &mut GameObject {
        let slot = Arc::make_mut(slot);
        slot.hidden.take();
        &mut slot.object
    }
''', '''/// One stored object and its remembered projections. [`Slot::write`] forgets
/// them, and a copied slot starts without them.
struct Slot {
    object: GameObject,
    /// What [`visibility::hide_object`] makes of `object`, once asked for.
    hidden: OnceLock<Arc<Slot>>,
    /// `object` with `display_visible_to_viewer` set, once asked for.
    visible: OnceLock<Arc<Slot>>,
}

impl Slot {
    fn new(object: GameObject) -> Arc<Self> {
        Arc::new(Self {
            object,
            hidden: OnceLock::new(),
            visible: OnceLock::new(),
        })
    }

    /// The object of this slot for writing, copying the slot first when it is
    /// shared. Every write to a stored object goes through here.
    #[inline]
    fn write(slot: &mut Arc<Self>) -> &mut GameObject {
        let slot = Arc::make_mut(slot);
        slot.hidden = OnceLock::new();
        slot.visible = OnceLock::new();
        &mut slot.object
    }
''')
sub(m, '''            visibility::hide_object(&mut object);
            Self::new(object)
        })
    }
}

impl Clone for Slot {
    fn clone(&self) -> Self {
        Self {
            object: self.object.clone(),
            hidden: OnceLock::new(),
        }
    }
}
''', '''            visibility::hide_object(&mut object);
            Self::new(object)
        })
    }

    /// The slot holding this object marked visible.
    fn visible(&self) -> &Arc<Self> {
        self.visible.get_or_init(|| {
            let mut object = self.object.clone();
            object.display_visible_to_viewer = true;
            Self::new(object)
        })
    }
}

impl Clone for Slot {
    fn clone(&self) -> Self {
        Self {
            object: self.object.clone(),
            hidden: OnceLock::new(),
            visible: OnceLock::new(),
        }
    }
}
''')
sub(m, '''        let hidden = Arc::clone(self.objects[position].hidden());
        Arc::make_mut(&mut self.objects)[position] = hidden;
    }
''', '''        let hidden = Arc::clone(self.objects[position].hidden());
        Arc::make_mut(&mut self.objects)[position] = hidden;
    }

    /// Sets `display_visible_to_viewer` of every object to `visible(object)`.
    ///
    /// An object shared with another map is replaced by its remembered visible
    /// form, so marking the same unwritten object in many clones copies nothing.
    pub(crate) fn mark_visible(&mut self, visible: impl Fn(&GameObject) -> bool) {
        let changing: Vec<usize> = self
            .values()
            .enumerate()
            .filter(|(_, object)| object.display_visible_to_viewer != visible(object))
            .map(|(position, _)| position)
            .collect();
        if changing.is_empty() {
            return;
        }
        let objects = Arc::make_mut(&mut self.objects);
        for position in changing {
            let slot = &mut objects[position];
            let is_visible = !slot.object.display_visible_to_viewer;
            if is_visible && Arc::get_mut(slot).is_none() {
                *slot = Arc::clone(slot.visible());
            } else {
                Slot::write(slot).display_visible_to_viewer = is_visible;
            }
        }
    }
''')
sub(m, '''    /// `restricted_to` keeps the selected objects as the same allocations,
''', '''    /// `mark_visible` leaves the map as writing the flag of every object would,
    /// shares the visible form between maps that mark one shared object, and
    /// forgets it when the object is written.
    #[test]
    fn mark_visible_sets_the_flag_like_a_full_sweep() {
        let id = ObjectId(2);
        let mut original: ObjectMap = (1..=5)
            .map(|id| (ObjectId(id), card_with_an_identity(id)))
            .collect();
        original
            .get_mut(&ObjectId(4))
            .expect("object exists")
            .display_visible_to_viewer = true;
        let shown = |object: &GameObject| object.id.0 < 4;
        let marked = |map: &ObjectMap| {
            let mut map = map.clone();
            map.mark_visible(shown);
            map
        };
        let swept = |map: &ObjectMap| {
            let mut map = map.clone();
            for (_, object) in map.iter_mut() {
                object.display_visible_to_viewer = shown(object);
            }
            map
        };
        let (first, second) = (marked(&original), marked(&original));
        assert_eq!(format!("{first:?}"), format!("{:?}", swept(&original)));
        assert!(first[&id].display_visible_to_viewer);
        assert!(!original[&id].display_visible_to_viewer);
        assert!(first.shares_object_with(&second, id));
        assert!(first.shares_object_with(&original, ObjectId(5)));

        original.get_mut(&id).expect("object exists").tapped = true;
        let third = marked(&original);
        assert!(third[&id].tapped);
        assert_eq!(format!("{third:?}"), format!("{:?}", swept(&original)));
        let mut own = original[&id].clone();
        own.display_visible_to_viewer = false;
        let mut unshared: ObjectMap = std::iter::once((id, own)).collect();
        unshared.mark_visible(|_| true);
        assert!(unshared[&id].display_visible_to_viewer);
    }

    /// `restricted_to` keeps the selected objects as the same allocations,
''')
v = "game/visibility.rs"
sub(v, '''    let visible_to_viewer =
        |object: &crate::game::game_object::GameObject| object.name != HIDDEN_CARD_NAME;
    filtered.objects.update_where(
        |_, object| object.display_visible_to_viewer != visible_to_viewer(object),
        |_, object| object.display_visible_to_viewer = visible_to_viewer(object),
    );
''', '''    filtered
        .objects
        .mark_visible(|object| object.name != HIDDEN_CARD_NAME);
''')
print("ok")
