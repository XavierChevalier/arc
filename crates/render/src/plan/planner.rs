use super::area::Area;
use super::clip::{ClipMark, ClipStack};
use super::flatten::needs_flattening;
use super::transform::Transform;
use super::{Assets, Plan, Step};
use crate::records::{Instance, Kind};
use solstice_ui::scene::{Command, Layer, TextureId};

/// Below this, a layer is not worth drawing.
const INVISIBLE: f32 = 1.0 / 512.0;

/// Walks the display list with the current transform, clips and opacity.
pub(super) struct Planner<'a> {
    pub(super) plan: &'a mut Plan,
    pub(super) assets: &'a mut dyn Assets,
    pub(super) size: [u32; 2],
    /// Physical pixels per logical pixel, before any layer.
    pub(super) device_scale: f32,
    pub(super) transform: Transform,
    pub(super) clips: ClipStack,
    /// Opacity that commands apply themselves, their layer not being drawn aside.
    pub(super) opacity: f32,
    /// What is painted on each open target: the frame, then nested groups.
    pub(super) targets: Vec<Target>,
    scopes: Vec<Scope>,
    batch: Option<Batch>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Target {
    pub(super) opacity: f32,
    pub(super) painted: Area,
}

struct Batch {
    first: u32,
    picture: Option<TextureId>,
}

/// State to restore at the end of a layer.
struct Scope {
    transform: Transform,
    clips: ClipMark,
    opacity: f32,
    /// Index of the step that opened the group, if the layer is one.
    group: Option<usize>,
}

impl<'a> Planner<'a> {
    pub(super) fn new(
        plan: &'a mut Plan,
        assets: &'a mut dyn Assets,
        size: [u32; 2],
        scale: f32,
    ) -> Self {
        let whole = Area([0.0, 0.0, size[0] as f32, size[1] as f32]);
        Self {
            plan,
            assets,
            size,
            device_scale: scale,
            transform: Transform::scaling(scale),
            clips: ClipStack::new(whole),
            opacity: 1.0,
            targets: vec![Target {
                opacity: 1.0,
                painted: Area::EMPTY,
            }],
            scopes: Vec::new(),
            batch: None,
        }
    }

    pub(super) fn run(mut self, commands: &[Command]) {
        let mut index = 0;
        while let Some(command) = commands.get(index) {
            index += 1;
            match command {
                Command::Push(layer) => {
                    let end = matching_pop(commands, index);
                    if self.is_hidden(layer) {
                        index = end + 1;
                    } else {
                        self.enter(layer, &commands[index..end]);
                    }
                }
                Command::Pop => self.leave(),
                command => self.draw(command),
            }
        }
        // A display list that forgets to pop still ends well.
        while !self.scopes.is_empty() {
            self.leave();
        }
        self.end_batch();
    }

    fn draw(&mut self, command: &Command) {
        match command {
            Command::Quad(quad) => self.quad(quad),
            Command::Text(run) => self.text(run),
            Command::Icon(icon) => self.icon(icon),
            Command::Picture(picture) => self.picture(picture),
            Command::Stroke(stroke) => self.stroke(stroke),
            Command::Backdrop {
                rect,
                corners,
                radius,
            } => self.backdrop(rect, *corners, *radius),
            Command::Grain {
                rect,
                corners,
                amount,
            } => self.grain(rect, *corners, *amount),
            Command::Push(_) | Command::Pop => {}
        }
    }

    fn is_hidden(&self, layer: &Layer) -> bool {
        let clipped_out = layer.clip.is_some_and(|(rect, _)| {
            let area = Area::around(&self.transform.rect(&rect));
            area.intersect(self.clips.area()).is_empty()
        });
        clipped_out || layer.opacity * self.opacity < INVISIBLE || layer.scale <= 0.0
    }

    fn enter(&mut self, layer: &Layer, content: &[Command]) {
        let mut scope = Scope {
            transform: self.transform,
            clips: self.clips.mark(),
            opacity: self.opacity,
            group: None,
        };
        if let Some((rect, corners)) = &layer.clip {
            let rect = self.transform.rect(rect);
            let radii = self.transform.corners(*corners, &rect);
            self.clips.enter(rect, radii);
        }
        self.transform = self.transform.enter(layer);
        self.opacity *= layer.opacity.min(1.0);
        if self.opacity < 1.0 - INVISIBLE && needs_flattening(content) {
            self.end_batch();
            scope.group = Some(self.plan.steps.len());
            self.plan.steps.push(Step::OpenGroup);
            self.targets.push(Target {
                opacity: self.opacity,
                painted: Area::EMPTY,
            });
            self.clips.start_group();
            self.opacity = 1.0;
        }
        self.scopes.push(scope);
    }

    fn leave(&mut self) {
        let Some(scope) = self.scopes.pop() else {
            return;
        };
        if let Some(opened_at) = scope.group {
            self.close_group(opened_at, scope.clips);
        }
        self.transform = scope.transform;
        self.clips.leave(scope.clips);
        self.opacity = scope.opacity;
    }

    fn close_group(&mut self, opened_at: usize, mark: ClipMark) {
        self.end_batch();
        let Some(group) = self.targets.pop() else {
            return;
        };
        if group.painted.is_empty() {
            self.plan.steps.truncate(opened_at);
            return;
        }
        self.clips.end_group(mark);
        let mut instance = Instance::new(Kind::Group, group.painted.0);
        instance.extra[0] = group.opacity;
        if let Some(instance) = self.append(instance) {
            self.plan.steps.push(Step::CloseGroup { instance });
        }
    }

    /// Adds an instance to the current draw, or to a new one if it needs another picture.
    pub(super) fn push(&mut self, instance: Instance, picture: Option<TextureId>) {
        let Some(index) = self.append(instance) else {
            return;
        };
        let compatible = self.batch.as_mut().filter(|batch| {
            batch.picture.is_none() || picture.is_none() || batch.picture == picture
        });
        if let Some(batch) = compatible {
            batch.picture = batch.picture.or(picture);
        } else {
            self.write_batch(index);
            self.batch = Some(Batch {
                first: index,
                picture,
            });
        }
    }

    /// Cuts an instance to what is visible and stores it, outside of any draw.
    pub(super) fn append(&mut self, mut instance: Instance) -> Option<u32> {
        let area = Area(instance.bounds).intersect(self.clips.area());
        if area.is_empty() {
            return None;
        }
        instance.bounds = area.0;
        let clips = self.clips.range_for(&area, &mut self.plan.clips);
        if let Some(target) = self.targets.last_mut() {
            target.painted = target.painted.union(area);
        }
        self.plan.instances.push(instance.clipped_by(clips));
        Some(self.plan.instances.len() as u32 - 1)
    }

    pub(super) fn end_batch(&mut self) {
        self.write_batch(self.plan.instances.len() as u32);
    }

    fn write_batch(&mut self, end: u32) {
        if let Some(Batch { first, picture }) = self.batch.take() {
            self.plan.steps.push(Step::Draw {
                instances: first..end,
                picture,
            });
        }
    }
}

/// Index of the `Pop` closing the layer whose content starts at `start`, or the end of the list.
fn matching_pop(commands: &[Command], start: usize) -> usize {
    let mut depth = 0_usize;
    for (index, command) in commands.iter().enumerate().skip(start) {
        match command {
            Command::Push(_) => depth += 1,
            Command::Pop if depth == 0 => return index,
            Command::Pop => depth -= 1,
            _ => {}
        }
    }
    commands.len()
}
