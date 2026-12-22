use super::*;
use crate::layout::SIDEBAR_WIDTH;
use crate::workspace::MAX_PANES;
use proptest::prelude::*;

fn window<'a>(mode: SidebarMode, side: SidebarSide) -> WindowState<'a> {
    WindowState {
        size: Size::new(1200.0, 800.0),
        sidebar: SidebarState {
            mode,
            width: 240.0,
            side,
        },
        toolbar: false,
        split: None,
        fullscreen_pane: None,
        side_panel: None,
    }
}

#[test]
fn a_docked_sidebar_pushes_the_card_aside() {
    let layout = WindowLayout::new(&window(SidebarMode::Docked, SidebarSide::Left));
    assert_eq!(layout.sidebar, Some(Rect::new(8.0, 8.0, 240.0, 784.0)));
    assert_eq!(layout.card, Rect::new(256.0, 8.0, 936.0, 784.0));
}

#[test]
fn a_sidebar_on_the_right_mirrors_the_one_on_the_left() {
    let layout = WindowLayout::new(&window(SidebarMode::Docked, SidebarSide::Right));
    assert_eq!(layout.sidebar, Some(Rect::new(952.0, 8.0, 240.0, 784.0)));
    assert_eq!(layout.card, Rect::new(8.0, 8.0, 936.0, 784.0));
}

#[test]
fn a_floating_sidebar_leaves_the_card_alone() {
    let hidden = WindowLayout::new(&window(SidebarMode::Hidden, SidebarSide::Left));
    let floating = WindowLayout::new(&window(SidebarMode::Floating, SidebarSide::Left));
    assert_eq!(hidden.card, floating.card);
    assert_eq!(hidden.sidebar, None);
    assert_eq!(floating.sidebar, Some(hidden.floating_sidebar));
}

#[test]
fn the_toolbar_sits_above_the_card() {
    let layout = WindowLayout::new(&WindowState {
        toolbar: true,
        ..window(SidebarMode::Hidden, SidebarSide::Left)
    });
    assert_eq!(layout.toolbar, Some(Rect::new(8.0, 8.0, 1184.0, 34.0)));
    assert_eq!(layout.card, Rect::new(8.0, 50.0, 1184.0, 742.0));
}

#[test]
fn a_side_panel_takes_room_from_the_card_away_from_the_sidebar() {
    let beside = |side| {
        let layout = WindowLayout::new(&WindowState {
            side_panel: Some(300.0),
            toolbar: true,
            ..window(SidebarMode::Docked, side)
        });
        (layout.side_panel.unwrap(), layout.card)
    };
    let (panel, card) = beside(SidebarSide::Left);
    assert_eq!(panel, Rect::new(892.0, 50.0, 300.0, 742.0));
    assert_eq!(card, Rect::new(256.0, 50.0, 628.0, 742.0));
    let (panel, card) = beside(SidebarSide::Right);
    assert_eq!(panel, Rect::new(8.0, 50.0, 300.0, 742.0));
    assert_eq!(card, Rect::new(316.0, 50.0, 628.0, 742.0));
}

#[test]
fn a_side_panel_leaves_half_of_a_small_window_to_the_page() {
    let layout = WindowLayout::new(&WindowState {
        size: Size::new(400.0, 400.0),
        side_panel: Some(300.0),
        ..window(SidebarMode::Hidden, SidebarSide::Left)
    });
    assert!((layout.side_panel.unwrap().width - layout.card.width).abs() < 0.01);
}

#[test]
fn a_fullscreen_page_hides_everything_else() {
    let layout = WindowLayout::new(&WindowState {
        toolbar: true,
        split: Some(SplitState {
            axis: SplitAxis::Row,
            ratios: &[0.5, 0.5],
        }),
        fullscreen_pane: Some(1),
        ..window(SidebarMode::Docked, SidebarSide::Left)
    });
    let whole = Rect::new(0.0, 0.0, 1200.0, 800.0);
    assert_eq!(
        layout.panes,
        [Pane {
            index: 1,
            rect: whole
        }]
    );
    assert_eq!((layout.sidebar, layout.toolbar), (None, None));
    assert!(layout.dividers.is_empty());
    assert!(layout.card_radius.abs() < f32::EPSILON);
}

#[test]
fn in_a_small_window_the_sidebar_shrinks_before_the_page() {
    let layout = WindowLayout::new(&WindowState {
        size: Size::new(460.0, 400.0),
        ..window(SidebarMode::Docked, SidebarSide::Left)
    });
    assert!((layout.card.width - CARD_MIN_WIDTH).abs() < 0.01);
}

#[test]
fn a_preview_leaves_a_border_of_the_card_visible() {
    let card = Rect::new(100.0, 8.0, 1000.0, 700.0);
    let preview = preview_card(card);
    assert_eq!(preview.center(), card.center());
    assert!(preview.width < card.width && preview.height < card.height);
    assert!(preview_card(Rect::new(0.0, 0.0, 4000.0, 900.0)).width <= 1200.0);
}

fn any_state() -> impl Strategy<Value = (Size, SidebarState, bool, SplitAxis, Vec<f32>)> {
    let mode = prop_oneof![
        Just(SidebarMode::Docked),
        Just(SidebarMode::Floating),
        Just(SidebarMode::Hidden)
    ];
    let side = prop_oneof![Just(SidebarSide::Left), Just(SidebarSide::Right)];
    let axis = prop_oneof![Just(SplitAxis::Row), Just(SplitAxis::Column)];
    (
        (0.0_f32..4000.0, 0.0_f32..3000.0).prop_map(|(w, h)| Size::new(w, h)),
        (mode, 0.0_f32..(4.0 * SIDEBAR_WIDTH), side).prop_map(|(mode, width, side)| SidebarState {
            mode,
            width,
            side,
        }),
        any::<bool>(),
        axis,
        prop::collection::vec(0.01_f32..1.0, 1..=MAX_PANES),
    )
}

/// `inner` is inside `outer`, give or take rounding.
fn holds(outer: Rect, inner: Rect) -> bool {
    inner.width >= 0.0
        && inner.height >= 0.0
        && inner.x >= outer.x - 0.01
        && inner.y >= outer.y - 0.01
        && inner.right() <= outer.right() + 0.01
        && inner.bottom() <= outer.bottom() + 0.01
}

proptest! {
    #[test]
    fn nothing_overlaps_nor_leaves_the_window(
        (size, sidebar, toolbar, axis, ratios) in any_state(),
        panel in prop::option::of(0.0_f32..600.0),
    ) {
        let layout = WindowLayout::new(&WindowState {
            size,
            sidebar,
            toolbar,
            split: Some(SplitState { axis, ratios: &ratios }),
            fullscreen_pane: None,
            side_panel: panel,
        });
        let window = Rect::new(0.0, 0.0, size.width, size.height);
        // Shrunk a little: rounding may let neighbours touch.
        let overlap = |a: Rect, b: Rect| a.inset(0.01).intersects(&b.inset(0.01));

        prop_assert!(holds(window, layout.card));
        prop_assert!(holds(window, layout.floating_sidebar));
        prop_assert!(holds(layout.card, preview_card(layout.card)));
        if let Some(bar) = layout.toolbar {
            prop_assert!(holds(window, bar) && !overlap(bar, layout.card));
        }
        if let Some(panel) = layout.side_panel {
            prop_assert!(holds(window, panel) && !overlap(panel, layout.card));
            prop_assert!(layout.toolbar.is_none_or(|bar| !overlap(bar, panel)));
        }
        if sidebar.mode == SidebarMode::Docked {
            let docked = layout.sidebar.unwrap();
            prop_assert!(holds(window, docked) && !overlap(docked, layout.card));
        }
        for (index, pane) in layout.panes.iter().enumerate() {
            prop_assert!(holds(layout.card, pane.rect));
            for other in &layout.panes[index + 1..] {
                prop_assert!(!overlap(pane.rect, other.rect));
            }
        }
        let covered: f32 = layout.panes.iter().map(|p| p.rect.width * p.rect.height).sum::<f32>()
            + layout.dividers.iter().map(|d| d.rect.width * d.rect.height).sum::<f32>();
        let card = layout.card.width * layout.card.height;
        prop_assert!((covered - card).abs() <= 1.0 + card * 1e-3);
    }
}
