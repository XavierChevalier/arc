use super::area::Area;
use super::blur::{Blur, readable};
use super::planner::Planner;
use super::stroke;
use super::{BackdropStep, Step};
use crate::oklab;
use crate::records::{Instance, Kind, StopRecord, premultiplied};
use solstice_ui::scene::{Color, Corners, Fill, GradientStop, Quad, Rect, Shadow, Stroke};

/// A shadow without blur still needs a soft edge, as wide as the one of a shape.
const SHARPEST_SHADOW: f32 = 0.3;

/// Opacity of the strongest speck of grain when the amount is one.
const GRAIN_STRENGTH: f32 = 0.4;

fn centered(rect: &Rect) -> [f32; 4] {
    let [x, y] = rect.center();
    [x, y, rect.width / 2.0, rect.height / 2.0]
}

fn is_drawable(rect: &Rect) -> bool {
    rect.width > 0.0 && rect.height > 0.0
}

impl Planner<'_> {
    pub(super) fn quad(&mut self, quad: &Quad) {
        let rect = self.transform.rect(&quad.rect);
        if !is_drawable(&rect) {
            return;
        }
        let mut instance = Instance::new(Kind::Quad, Area::around(&rect).0);
        instance.shape = centered(&rect);
        instance.radii = self.transform.corners(quad.corners, &rect);
        instance.extra[1] = self.opacity;
        let mut visible = self.fill(&mut instance, &quad.fill, &rect);
        if let Some(border) = quad.border.filter(|border| border.color.a > 0.0) {
            instance.border = premultiplied(border.color);
            instance.extra[0] = border.width * self.transform.scale;
            visible |= border.width > 0.0;
        }
        if let Some(shadow) = quad.shadow.filter(|shadow| shadow.color.a > 0.0) {
            self.cast_shadow(&mut instance, &shadow, &rect);
            visible = true;
        }
        if visible {
            self.push(instance, None);
        }
    }

    fn cast_shadow(&self, instance: &mut Instance, shadow: &Shadow, rect: &Rect) {
        let scale = self.transform.scale;
        let sigma = (shadow.blur * scale / 2.0).max(SHARPEST_SHADOW);
        let [x, y] = shadow.offset.map(|offset| offset * scale);
        let spread = shadow.spread * scale;
        instance.shadow = premultiplied(shadow.color);
        instance.drop = [x, y, spread, sigma];
        let mut cast = rect.inset(-(spread + 3.0 * sigma));
        cast.x += x;
        cast.y += y;
        let bounds = Area(instance.bounds).union(Area::around(&cast));
        instance.bounds = bounds.0;
    }

    /// Returns whether the fill shows at all.
    fn fill(&mut self, instance: &mut Instance, fill: &Fill, rect: &Rect) -> bool {
        match fill {
            Fill::Solid(color) => {
                instance.fill = premultiplied(*color);
                color.a > 0.0
            }
            Fill::Linear { stops, .. } if stops.len() < 2 => {
                let color = stops.first().map_or(Color::TRANSPARENT, |stop| stop.color);
                instance.fill = premultiplied(color);
                color.a > 0.0
            }
            Fill::Linear { angle, stops } => {
                instance.fill = gradient_axis(*angle, rect);
                instance.tags[2] = self.plan.stops.len() as u32;
                instance.tags[3] = stops.len() as u32;
                self.plan.stops.extend(stop_records(stops));
                stops.iter().any(|stop| stop.color.a > 0.0)
            }
        }
    }

    pub(super) fn stroke(&mut self, stroke: &Stroke) {
        let width = stroke.width * self.transform.scale;
        let color = stroke.color.alpha(self.opacity);
        if width <= 0.0 || color.a <= 0.0 {
            return;
        }
        // A line thinner than a pixel is a fainter line of one pixel.
        let radius = width.max(1.0) / 2.0;
        let color = premultiplied(color.alpha(width.min(1.0)));
        let points: Vec<[f32; 2]> = stroke
            .points
            .iter()
            .map(|point| self.transform.point(*point))
            .collect();
        let visible = self.clips.area();
        for tile in stroke::tiles(&points, radius, visible, &mut self.plan.segments) {
            let mut instance = Instance::new(Kind::Stroke, tile.area.0);
            instance.fill = color;
            instance.extra[0] = radius;
            instance.tags[2] = tile.first;
            instance.tags[3] = tile.count;
            self.push(instance, None);
        }
    }

    pub(super) fn grain(&mut self, rect: &Rect, corners: Corners, amount: f32) {
        let rect = self.transform.rect(rect);
        let strength = amount.clamp(0.0, 1.0) * GRAIN_STRENGTH * self.opacity;
        if strength <= 0.0 || !is_drawable(&rect) {
            return;
        }
        let mut instance = Instance::new(Kind::Grain, Area::around(&rect).0);
        instance.shape = centered(&rect);
        instance.radii = self.transform.corners(corners, &rect);
        instance.fill = [rect.x.round(), rect.y.round(), 0.0, 0.0];
        // Finer than the logical pixel on dense screens, yet never invisible.
        let speck = (self.device_scale * 0.6).round().max(1.0);
        instance.extra = [0.0, strength, speck, 0.0];
        self.push(instance, None);
    }

    pub(super) fn backdrop(&mut self, rect: &Rect, corners: Corners, radius: f32) {
        let rect = self.transform.rect(rect);
        let visible = Area::around(&rect).intersect(self.clips.area());
        let sigma = radius * self.transform.scale / 2.0;
        let Some(blur) = Blur::with_sigma(sigma).filter(|_| !visible.is_empty()) else {
            return;
        };
        let whole = Area([0.0, 0.0, self.size[0] as f32, self.size[1] as f32]);
        let region = visible.outset(blur.reach().ceil()).intersect(whole);
        let painted = |(level, target): (usize, &super::planner::Target)| {
            let touched = !target.painted.intersect(region).is_empty();
            touched.then_some((level, target.opacity))
        };
        // Groups are drawn aside, but glass shows everything that will end up behind it.
        let sources: Vec<(usize, f32)> = (self.targets.iter().enumerate())
            .filter_map(painted)
            .collect();
        if sources.is_empty() {
            return;
        }
        self.end_batch();
        let mut instance = Instance::new(Kind::Backdrop, visible.0);
        instance.shape = centered(&rect);
        instance.radii = self.transform.corners(corners, &rect);
        instance.fill = readable(region, 1, self.size);
        instance.extra = [blur.spread, blur.strength * self.opacity, 0.0, 0.0];
        let Some(instance) = self.append(instance) else {
            return;
        };
        let first = self.plan.regions.len() as u32;
        let gathers = sources
            .iter()
            .map(|(_, opacity)| blur.gather(region, self.size, *opacity));
        self.plan.regions.extend(gathers);
        self.plan.regions.extend(blur.passes(region, self.size));
        self.plan.steps.push(Step::Backdrop(BackdropStep {
            depth: blur.depth,
            sources: sources.into_iter().map(|(level, _)| level).collect(),
            regions: first..self.plan.regions.len() as u32,
            instance,
        }));
    }
}

/// Origin of the gradient, then the vector whose dot product with a position gives the offset.
/// The line is just long enough for the first and last colours to reach the corners.
fn gradient_axis(angle: f32, rect: &Rect) -> [f32; 4] {
    let (sin, cos) = angle.to_radians().sin_cos();
    let direction = [sin, -cos];
    let length = (rect.width * sin).abs() + (rect.height * cos).abs();
    let [x, y] = rect.center();
    [
        x - direction[0] * length / 2.0,
        y - direction[1] * length / 2.0,
        direction[0] / length,
        direction[1] / length,
    ]
}

fn stop_records(stops: &[GradientStop]) -> impl Iterator<Item = StopRecord> {
    stops.iter().scan(0.0_f32, |reached, stop| {
        *reached = reached.max(stop.offset);
        Some(StopRecord {
            lab: oklab::premultiplied(stop.color),
            offset: *reached,
            unused: [0.0; 3],
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offset_at([x, y, along_x, along_y]: [f32; 4], point: [f32; 2]) -> f32 {
        (point[0] - x) * along_x + (point[1] - y) * along_y
    }

    #[test]
    fn a_gradient_at_zero_degrees_goes_up() {
        let axis = gradient_axis(0.0, &Rect::new(0.0, 0.0, 40.0, 100.0));
        assert!(offset_at(axis, [20.0, 100.0]).abs() < 1e-4);
        assert!((offset_at(axis, [20.0, 0.0]) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_diagonal_gradient_ends_exactly_in_the_corners() {
        let axis = gradient_axis(135.0, &Rect::new(10.0, 10.0, 80.0, 30.0));
        assert!(offset_at(axis, [10.0, 10.0]).abs() < 1e-4);
        assert!((offset_at(axis, [90.0, 40.0]) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn stops_never_go_backwards() {
        let stop = |offset| GradientStop {
            offset,
            color: Color::WHITE,
        };
        let offsets: Vec<f32> = stop_records(&[stop(0.0), stop(0.8), stop(0.3)])
            .map(|record| record.offset)
            .collect();
        assert_eq!(offsets, [0.0, 0.8, 0.8]);
    }
}
