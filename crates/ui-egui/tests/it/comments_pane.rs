//! The Comments pane: one Show Comments button, and a pane that keeps its width (#710).

use egui::{Event, Modifiers, PointerButton, Pos2, accesskit::Role, pos2, vec2};
use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

const WIDTH: f32 = 1200.0;

fn harness() -> Harness {
    let mut session = Session::new();
    session.new_workbook();
    let mut h = crate::common::builder().with_step_dt(1.0 / 60.0).with_size(vec2(WIDTH, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.run_steps(4);
    h
}

fn grid_right(h: &Harness) -> f32 {
    h.state().grid.rect.unwrap().right()
}

/// A comment whose author line and reply row are wide enough to push the pane if they don't wrap.
fn open_pane_on_long_comment(h: &mut Harness) {
    let text = "A long comment that should wrap inside the pane instead of pushing it wider. ".repeat(6);
    let author = "Someone With A Rather Long Display Name, Finance Department, Head Office";
    h.state_mut().run("review.newComment", json!({"cell": "B2", "text": text, "author": author})).unwrap();
    h.state_mut().run("review.showComments", json!({"on": true})).unwrap();
    h.run_steps(3);
}

fn drag(h: &mut Harness, from: Pos2, to: Pos2) {
    let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    h.input_mut().events.extend([Event::PointerMoved(from), press(from, true)]);
    h.step();
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        h.input_mut().events.push(Event::PointerMoved(from + (to - from) * t));
        h.step();
    }
    h.input_mut().events.push(press(to, false));
    h.run_steps(3);
}

fn click_at(h: &mut Harness, pos: Pos2) {
    let press = Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE };
    let release = Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE };
    h.input_mut().events.extend([Event::PointerMoved(pos), press]);
    h.run_steps(1);
    h.input_mut().events.push(release);
    h.run_steps(2);
}

fn click_comment_input(h: &mut Harness) {
    let rect = h.get_by_role_and_label(Role::MultilineTextInput, "Write a comment").rect();
    click_at(h, rect.center());
}

fn tap_label(h: &mut Harness, label: &str) {
    let rect = h.get_by_label(label).rect();
    click_at(h, rect.center());
}

fn type_text(h: &mut Harness, text: &str) {
    h.input_mut().events.push(Event::Text(text.into()));
    h.run_steps(2);
}

#[test]
fn the_pane_does_not_grow_on_its_own_and_keeps_a_manual_resize() {
    let mut h = harness();
    // Between the grid and the right edge of the window, before any pane is open.
    let gutter = WIDTH - grid_right(&h);
    open_pane_on_long_comment(&mut h);
    let opened = grid_right(&h);
    assert!(WIDTH - opened < WIDTH / 2.0, "the pane opens at its default width, got {}", WIDTH - opened);
    h.run_steps(60);
    assert_eq!(grid_right(&h), opened, "the pane must not widen itself frame after frame");

    // Drag the pane's left edge 150px to the left: the new width stays.
    let edge = pos2(opened + gutter, 450.0);
    drag(&mut h, edge, edge - vec2(150.0, 0.0));
    let resized = grid_right(&h);
    // The grab point is a few pixels off the exact edge, so allow some slack on the 150px.
    assert!(opened - resized > 120.0, "the drag widens the pane, grid edge {opened} -> {resized}");
    h.run_steps(60);
    assert_eq!(grid_right(&h), resized, "a manual resize must hold");

    // Dragged almost to the window's left edge, the pane stops at half the window.
    let edge = pos2(resized + gutter, 450.0);
    drag(&mut h, edge, pos2(60.0, 450.0));
    assert!(grid_right(&h) > WIDTH / 2.0 - gutter - 30.0, "the pane is capped at half the window, grid edge {}", grid_right(&h));
}

/// How many separate ribbon buttons show `tip` when hovered, scanning the big-button row.
fn buttons_with_tip(h: &mut Harness, tip: &str) -> usize {
    h.ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
    let (mut count, mut inside) = (0, false);
    let mut x = 2.0;
    while x < WIDTH {
        h.input_mut().events.push(Event::PointerMoved(pos2(x, 120.0)));
        h.run_steps(6);
        let shown = h.query_all_by_value(tip).next().is_some();
        if shown && !inside {
            count += 1;
        }
        inside = shown;
        x += 8.0;
    }
    count
}

#[test]
fn review_has_a_single_show_comments_button() {
    let mut h = harness();
    h.state_mut().ui.ribbon_tab = "Review".into();
    h.run_steps(2);
    // The scan has to find a known single button, or a count of one below would prove nothing.
    assert_eq!(buttons_with_tip(&mut h, "New Comment"), 1);
    assert_eq!(buttons_with_tip(&mut h, "Comments pane"), 1);
}

#[test]
fn comment_action_opens_panel_and_posts_to_the_selected_cell() {
    let mut h = harness();
    h.state_mut().grid.touch_ui = true;
    h.run_steps(2);

    h.get_by_label("Comment").click();
    h.run_steps(2);
    assert!(h.state().session.comments_pane);
    click_comment_input(&mut h);
    type_text(&mut h, "A real comment");
    assert_eq!(h.get_by_role_and_label(Role::MultilineTextInput, "Write a comment").value().as_deref(), Some("A real comment"));
    tap_label(&mut h, "Post");
    h.run_steps(2);

    let comment = h.state().session.active().and_then(|doc| doc.wb.active().and_then(|sheet| sheet.comments.get(&doc.selection.active)));
    assert_eq!(comment.map(|comment| comment.text.as_str()), Some("A real comment"));

    click_comment_input(&mut h);
    type_text(&mut h, "A reply");
    tap_label(&mut h, "Post");
    h.run_steps(2);
    let comment = h.state().session.active().and_then(|doc| doc.wb.active().and_then(|sheet| sheet.comments.get(&doc.selection.active)));
    assert_eq!(comment.map(|comment| comment.replies.last().map(|(_, text)| text.as_str())), Some(Some("A reply")));
}

#[test]
fn tapping_outside_with_a_draft_asks_before_discarding_or_switching_cells() {
    let mut h = harness();
    h.state_mut().grid.touch_ui = true;
    h.run_steps(2);
    h.get_by_label("Comment").click();
    h.run_steps(2);
    click_comment_input(&mut h);
    type_text(&mut h, "Keep this until I confirm");
    assert_eq!(h.get_by_role_and_label(Role::MultilineTextInput, "Write a comment").value().as_deref(), Some("Keep this until I confirm"));

    let target = {
        let app = h.state();
        let sheet = app.session.active().unwrap().wb.active().unwrap();
        app.grid.geo.as_ref().unwrap().screen_cell_rect(sheet, gridcraft_engine::core::CellRef::parse("J10").unwrap()).center()
    };
    click_at(&mut h, target);
    assert!(h.query_by_label("You have un-posted comments in this file").is_some());
    h.get_by_role_and_label(Role::Button, "Back to comment").click();
    h.run_steps(2);
    assert!(h.query_by_label("You have un-posted comments in this file").is_none());
    assert_eq!(h.state().session.active().unwrap().selection.active, gridcraft_engine::core::CellRef::default());

    click_at(&mut h, target);
    h.get_by_role_and_label(Role::Button, "Continue and discard comment").click();
    h.run_steps(2);
    assert_eq!(h.state().session.active().unwrap().selection.active, gridcraft_engine::core::CellRef::parse("J10").unwrap());
    assert!(h.state().session.active().unwrap().wb.active().unwrap().comments.is_empty());
}

#[test]
fn closing_the_comments_panel_keeps_the_draft_until_confirmed() {
    let mut h = harness();
    h.state_mut().grid.touch_ui = true;
    h.run_steps(2);
    h.get_by_label("Comment").click();
    h.run_steps(2);
    click_comment_input(&mut h);
    type_text(&mut h, "Saved by staying in the panel");
    assert_eq!(h.get_by_role_and_label(Role::MultilineTextInput, "Write a comment").value().as_deref(), Some("Saved by staying in the panel"));

    tap_label(&mut h, "Close");
    h.run_steps(2);
    assert!(h.query_by_label("You have un-posted comments in this file").is_some());
    tap_label(&mut h, "Back to comment");
    h.run_steps(2);
    tap_label(&mut h, "Post");
    h.run_steps(2);
    let comment = h.state().session.active().and_then(|doc| doc.wb.active().and_then(|sheet| sheet.comments.get(&doc.selection.active)));
    assert_eq!(comment.map(|comment| comment.text.as_str()), Some("Saved by staying in the panel"));
}

#[test]
fn ribbon_and_sheet_navigation_are_tappable() {
    let mut h = harness();
    h.get_by_role_and_label(Role::Tab, "Review").click();
    h.run_steps(2);
    assert_eq!(h.state().ui.ribbon_tab, "Review");
    h.get_by_label("New sheet (⇧F11)").click();
    h.run_steps(2);
    assert_eq!(h.state().session.active().unwrap().wb.sheets.len(), 2);
    assert_eq!(h.state().session.active().unwrap().wb.active_sheet(), 1);
    h.get_by_role_and_label(Role::Tab, "Sheet1").click();
    h.run_steps(2);
    assert_eq!(h.state().session.active().unwrap().wb.active_sheet(), 0);
}
