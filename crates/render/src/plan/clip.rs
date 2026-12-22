use super::area::Area;
use crate::records::{ClipRange, ClipRecord};
use solstice_ui::scene::Rect;

/// A rounded rectangle in physical pixels that hides everything outside it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Clip {
    rect: Rect,
    radii: [f32; 4],
}

impl Clip {
    /// Whether the clip leaves `area` untouched, soft edge included.
    fn contains(&self, area: &Area) -> bool {
        let Rect { x, y, .. } = self.rect;
        let [left, top, right, bottom] = area.0;
        if left < x || top < y || right > self.rect.right() || bottom > self.rect.bottom() {
            return false;
        }
        // The shape is convex: containing the four corners is containing everything.
        let clears = |radius: f32, across: f32, down: f32| {
            let (inside_x, inside_y) = (radius - across, radius - down);
            inside_x <= 0.0 || inside_y <= 0.0 || inside_x.hypot(inside_y) <= radius - 0.5
        };
        let [top_left, top_right, bottom_right, bottom_left] = self.radii;
        clears(top_left, left - x, top - y)
            && clears(top_right, self.rect.right() - right, top - y)
            && clears(
                bottom_right,
                self.rect.right() - right,
                self.rect.bottom() - bottom,
            )
            && clears(bottom_left, left - x, self.rect.bottom() - bottom)
    }

    fn record(&self) -> ClipRecord {
        let [x, y] = self.rect.center();
        ClipRecord {
            shape: [x, y, self.rect.width / 2.0, self.rect.height / 2.0],
            radii: self.radii,
        }
    }
}

/// The clips in force while planning, outermost first.
#[derive(Debug)]
pub(crate) struct ClipStack {
    clips: Vec<Clip>,
    /// Pixels that can still be touched, one entry per nested scope.
    areas: Vec<Area>,
    /// Clips below this index are applied to the open group as a whole, not to its content.
    base: usize,
    /// Records already written for a given set of clips.
    written: Vec<(Vec<Clip>, ClipRange)>,
}

/// What to give back to [`ClipStack::leave`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClipMark {
    clips: usize,
    areas: usize,
    base: usize,
}

impl ClipStack {
    pub(crate) fn new(target: Area) -> Self {
        Self {
            clips: Vec::new(),
            areas: vec![target],
            base: 0,
            written: Vec::new(),
        }
    }

    pub(crate) fn mark(&self) -> ClipMark {
        ClipMark {
            clips: self.clips.len(),
            areas: self.areas.len(),
            base: self.base,
        }
    }

    pub(crate) fn leave(&mut self, mark: ClipMark) {
        self.clips.truncate(mark.clips);
        self.areas.truncate(mark.areas);
        self.base = mark.base;
    }

    pub(crate) fn enter(&mut self, rect: Rect, radii: [f32; 4]) {
        let area = Area::around(&rect).intersect(self.area());
        self.areas.push(area);
        self.clips.push(Clip { rect, radii });
    }

    /// From now on, content is only cut by the clips to come: the group carries the others.
    pub(crate) fn start_group(&mut self) {
        self.base = self.clips.len();
    }

    /// Back to the clips around the group closed at `mark`, whose own clip stays in force.
    pub(crate) fn end_group(&mut self, mark: ClipMark) {
        self.base = mark.base;
    }

    /// The pixels still visible.
    pub(crate) fn area(&self) -> Area {
        self.areas.last().copied().unwrap_or(Area::EMPTY)
    }

    /// The records that cut something of `area`, written once per distinct set.
    pub(crate) fn range_for(&mut self, area: &Area, records: &mut Vec<ClipRecord>) -> ClipRange {
        let nested = &self.clips[self.base..];
        // Beyond the limit the innermost clips win: they are the tightest.
        let nested = &nested[nested.len().saturating_sub(MAX_NESTED)..];
        let cutting = || nested.iter().filter(|clip| !clip.contains(area));
        if cutting().next().is_none() {
            return ClipRange::default();
        }
        let same = |clips: &[Clip]| clips.iter().eq(cutting());
        if let Some((_, range)) = self.written.iter().find(|(clips, _)| same(clips)) {
            return *range;
        }
        let cutting: Vec<Clip> = cutting().copied().collect();
        let range = ClipRange {
            first: records.len() as u32,
            count: cutting.len() as u32,
        };
        records.extend(cutting.iter().map(Clip::record));
        self.written.push((cutting, range));
        range
    }
}

/// The count of clips is stored in a byte of the instance.
const MAX_NESTED: usize = 255;

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: Area = Area([0.0, 0.0, 100.0, 100.0]);

    fn rounded(stack: &mut ClipStack, x: f32, y: f32, side: f32, radius: f32) {
        stack.enter(Rect::new(x, y, side, side), [radius; 4]);
    }

    #[test]
    fn content_well_inside_a_clip_ignores_it() {
        let mut stack = ClipStack::new(TARGET);
        rounded(&mut stack, 10.0, 10.0, 80.0, 12.0);
        let mut records = Vec::new();
        let range = stack.range_for(&Area([30.0, 30.0, 60.0, 60.0]), &mut records);
        assert_eq!((range.count, records.len()), (0, 0));
    }

    #[test]
    fn content_under_a_rounded_corner_is_cut_by_it() {
        let mut stack = ClipStack::new(TARGET);
        rounded(&mut stack, 10.0, 10.0, 80.0, 12.0);
        let mut records = Vec::new();
        let range = stack.range_for(&Area([10.0, 10.0, 60.0, 60.0]), &mut records);
        assert_eq!((range.count, records.len()), (1, 1));
    }

    #[test]
    fn the_same_clips_are_written_once() {
        let mut stack = ClipStack::new(TARGET);
        rounded(&mut stack, 10.0, 10.0, 80.0, 12.0);
        let mut records = Vec::new();
        let first = stack.range_for(&Area([0.0, 0.0, 50.0, 50.0]), &mut records);
        let second = stack.range_for(&Area([0.0, 0.0, 90.0, 90.0]), &mut records);
        assert_eq!((first, records.len()), (second, 1));
    }

    #[test]
    fn the_visible_area_shrinks_with_each_clip_and_comes_back() {
        let mut stack = ClipStack::new(TARGET);
        let mark = stack.mark();
        rounded(&mut stack, 10.0, 10.0, 50.0, 0.0);
        rounded(&mut stack, 40.0, 40.0, 50.0, 0.0);
        assert_eq!(stack.area(), Area([40.0, 40.0, 60.0, 60.0]));
        stack.leave(mark);
        assert_eq!(stack.area(), TARGET);
    }

    #[test]
    fn the_content_of_a_group_leaves_outer_clips_to_the_group() {
        let mut stack = ClipStack::new(TARGET);
        rounded(&mut stack, 10.0, 10.0, 80.0, 12.0);
        stack.start_group();
        let mut records = Vec::new();
        let range = stack.range_for(&TARGET, &mut records);
        assert_eq!(range.count, 0);
        assert_eq!(stack.area(), Area([10.0, 10.0, 90.0, 90.0]));
    }
}
