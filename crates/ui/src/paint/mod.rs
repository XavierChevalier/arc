//! From a placed tree to a scene.

mod field;
mod scrollbars;
mod text;

use crate::element::Content;
use crate::geometry::{Transform, Viewport};
use crate::layout::{fitted_text, is_visible};
use crate::scene::{
    Border, Color, Command, Corners, Fill, Icon, Layer, Picture, Quad, Rect, Scene, TextureId,
};
use crate::style::Look;
use crate::text::{Paragraph, TextEngine};
use crate::tree::{Index, Node, Tree};
use std::sync::Arc;

/// What painting needs besides the tree.
pub(crate) struct Canvas<'a> {
    pub engine: &'a mut TextEngine,
    pub viewport: Viewport,
    /// For what moves on its own, in milliseconds.
    pub clock: f64,
    pub scene: &'a mut Scene,
}

/// Paints the tree over what the scene already holds.
pub(crate) fn paint<M>(tree: &mut Tree<M>, canvas: Canvas<'_>) {
    let roots = std::mem::take(&mut tree.roots);
    let mut painter = Painter { tree, canvas };
    for root in &roots {
        painter.paint_root(*root);
    }
    tree.roots = roots;
}

/// Paints one element and what it contains, out of its ancestors.
pub(crate) fn paint_alone<M>(tree: &mut Tree<M>, index: Index, canvas: Canvas<'_>) {
    Painter { tree, canvas }.paint_root(index);
}

struct Painter<'a, M> {
    tree: &'a mut Tree<M>,
    canvas: Canvas<'a>,
}

impl<M> Painter<'_, M> {
    /// A floating element is painted out of its ancestors, but moves and fades with them.
    fn paint_root(&mut self, root: Index) {
        let mut opacity = 1.0;
        for node in self.tree.path(root) {
            opacity *= if node.id == self.tree.nodes[root].id {
                1.0
            } else {
                node.shown.opacity
            };
            // A menu stays readable even if its button fades away.
            if node.flags.popup {
                break;
            }
        }
        let parent = self.tree.nodes[root].parent;
        let transform = parent.map_or(Transform::IDENTITY, |parent| {
            self.tree.nodes[parent].place.transform
        });
        if opacity <= 0.0 {
            return;
        }
        let layer = Layer {
            opacity,
            scale: transform.scale,
            offset: [transform.offset.x, transform.offset.y],
            ..Layer::default()
        };
        self.within(needs_layer(&layer).then_some(layer), |painter| {
            painter.paint_node(root);
        });
    }

    fn within(&mut self, layer: Option<Layer>, body: impl FnOnce(&mut Self)) {
        let Some(layer) = layer else {
            return body(self);
        };
        self.canvas.scene.push(Command::Push(layer));
        let start = self.canvas.scene.commands.len();
        body(self);
        if self.canvas.scene.commands.len() == start {
            // Nothing in there was visible: spare the renderer an empty group.
            self.canvas.scene.commands.pop();
        } else {
            self.canvas.scene.push(Command::Pop);
        }
    }

    fn paint_node(&mut self, index: Index) {
        let node = &mut self.tree.nodes[index];
        if !is_visible(&node.place) || node.shown.opacity <= 0.0 {
            return;
        }
        let padding = node.style.layout.padding;
        let width = node.place.rect.width - padding.left - padding.right;
        let paragraph = fitted_text(node, width, self.canvas.engine, self.canvas.viewport);

        let layer = own_layer(node);
        let inline = fades_inline(node);
        // One command can carry the opacity itself: no need to flatten a group.
        let (layer, fade) = if inline {
            (
                Layer {
                    opacity: 1.0,
                    ..layer
                },
                layer.opacity,
            )
        } else {
            (layer, 1.0)
        };
        self.within(needs_layer(&layer).then_some(layer), |painter| {
            // What has not unfolded yet is cut, even the texts of the element itself.
            let node = &painter.tree.nodes[index];
            let cut = node.collapse.is_some().then(|| edge(node));
            painter.within(cut, |painter| {
                painter.paint_box(index, fade);
                painter.paint_content(index, paragraph.as_ref(), fade);
                painter.paint_children(index);
            });
        });
    }

    fn paint_box(&mut self, index: Index, fade: f32) {
        let node = &self.tree.nodes[index];
        let (rect, look) = (node.place.rect, &node.style.look);
        let corners = look.corners;
        if look.backdrop > 0.0 {
            self.canvas.scene.push(Command::Backdrop {
                rect,
                corners,
                radius: look.backdrop,
            });
        }
        if look.fill.is_some() || look.shadow.is_some() || look.border.is_some() {
            let fill = look.fill.as_ref().map(|fill| faded(fill, fade));
            self.canvas.scene.push(Command::Quad(Quad {
                rect,
                corners,
                fill: fill.unwrap_or(Fill::Solid(Color::TRANSPARENT)),
                border: look.border.filter(|_| !border_goes_last(node)),
                shadow: look.shadow,
            }));
        }
        if look.grain > 0.0 {
            self.canvas.scene.push(Command::Grain {
                rect,
                corners,
                amount: look.grain,
            });
        }
    }

    fn paint_content(&mut self, index: Index, paragraph: Option<&Arc<Paragraph>>, fade: f32) {
        let node = &self.tree.nodes[index];
        let rect = node.place.rect;
        match &node.content {
            Content::None | Content::Moved => {}
            Content::Text(content) => {
                if let Some(paragraph) = paragraph {
                    text::paint(
                        node,
                        content,
                        paragraph,
                        fade,
                        self.canvas.viewport,
                        self.canvas.scene,
                    );
                }
            }
            Content::Field(content) => {
                if let Some(paragraph) = paragraph {
                    field::paint(
                        node,
                        content,
                        paragraph,
                        self.canvas.viewport,
                        self.canvas.scene,
                    );
                }
            }
            Content::Icon(name) => self.canvas.scene.push(Command::Icon(Icon {
                name,
                rect: content_box(node),
                color: node.style.text.color.alpha(fade),
            })),
            Content::Picture { texture, source } => {
                let picture = picture(*texture, *source, rect, &node.style.look, fade);
                self.canvas.scene.push(picture);
            }
            Content::Surface(id) => {
                let texture = TextureId::Page(*id);
                let picture = picture(texture, Rect::UNIT, rect, &node.style.look, fade);
                self.canvas.scene.push(picture);
            }
            Content::Custom(paint) => paint(rect, self.canvas.scene),
            Content::Gauge(gauge) => (gauge.paint)(gauge.shown, rect, self.canvas.scene),
            Content::Clock(paint) => paint(self.canvas.clock, rect, self.canvas.scene),
        }
    }

    fn paint_children(&mut self, index: Index) {
        let node = &self.tree.nodes[index];
        let (rect, corners) = (node.place.rect, node.style.look.corners);
        let is_parent = !node.children.is_empty();
        let clip = node.style.layout.clip.then(|| edge(node));
        let border = node.style.look.border.filter(|_| border_goes_last(node));
        if is_parent {
            self.within(clip, |painter| {
                for child in painter.tree.stacked(index) {
                    if !painter.tree.nodes[child].floats() {
                        painter.paint_node(child);
                    }
                }
                scrollbars::paint(&painter.tree.nodes[index], painter.canvas.scene);
            });
        }
        if let Some(border) = border {
            self.canvas.scene.push(outline(rect, corners, border));
        }
    }
}

/// Children cut by the edge of their parent would cover its border.
fn border_goes_last<M>(node: &Node<M>) -> bool {
    node.style.layout.clip && !node.children.is_empty()
}

fn outline(rect: Rect, corners: Corners, border: Border) -> Command {
    Command::Quad(Quad {
        rect,
        corners,
        fill: Fill::Solid(Color::TRANSPARENT),
        border: Some(border),
        shadow: None,
    })
}

fn picture(texture: TextureId, source: Rect, rect: Rect, look: &Look, fade: f32) -> Command {
    Command::Picture(Picture {
        texture,
        rect,
        source,
        corners: look.corners,
        opacity: fade,
    })
}

fn own_layer<M>(node: &Node<M>) -> Layer {
    let (rect, look, shown) = (node.place.rect, &node.style.look, &node.shown);
    Layer {
        clip: None,
        opacity: shown.opacity,
        scale: shown.scale,
        origin: [
            rect.x + rect.width * look.origin[0],
            rect.y + rect.height * look.origin[1],
        ],
        offset: shown.offset,
    }
}

/// Cuts what sticks out of the element.
fn edge<M>(node: &Node<M>) -> Layer {
    Layer {
        clip: Some((node.place.rect, node.style.look.corners)),
        ..Layer::default()
    }
}

fn needs_layer(layer: &Layer) -> bool {
    layer.opacity < 1.0
        || (layer.scale - 1.0).abs() > f32::EPSILON
        || layer
            .offset
            .iter()
            .any(|offset| offset.abs() > f32::EPSILON)
}

/// Whether the element is painted by a single command that knows about opacity.
fn fades_inline<M>(node: &Node<M>) -> bool {
    let look = &node.style.look;
    let only_fill =
        look.border.is_none() && look.shadow.is_none() && look.backdrop <= 0.0 && look.grain <= 0.0;
    node.children.is_empty()
        && match &node.content {
            Content::None => only_fill,
            Content::Text(content) => {
                let mut backgrounds = content.highlights.iter().map(|(_, h)| h.background);
                !look.paints() && backgrounds.all(|background| background.is_none())
            }
            Content::Icon(_) | Content::Picture { .. } | Content::Surface(_) => !look.paints(),
            _ => false,
        }
}

fn faded(fill: &Fill, fade: f32) -> Fill {
    let mut fill = fill.clone();
    match &mut fill {
        Fill::Solid(color) => *color = color.alpha(fade),
        Fill::Linear { stops, .. } => {
            for stop in stops {
                stop.color = stop.color.alpha(fade);
            }
        }
    }
    fill
}

fn content_box<M>(node: &Node<M>) -> Rect {
    let (rect, padding) = (node.place.rect, node.style.layout.padding);
    Rect::new(
        rect.x + padding.left,
        rect.y + padding.top,
        (rect.width - padding.left - padding.right).max(0.0),
        (rect.height - padding.top - padding.bottom).max(0.0),
    )
}
