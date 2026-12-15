//! Floating cell actions and touch selection grips.

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, TouchDeviceId, TouchId, TouchPhase};
use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn harness(session: Session) -> Harness {
    crate::support::stepped_harness(session)
}

fn touch(h: &mut Harness, phase: TouchPhase, pos: egui::Pos2) {
    let events = &mut h.input_mut().events;
    events.push(Event::Touch { device_id: TouchDeviceId(1), id: TouchId(0), phase, pos, force: None });
    match phase {
        TouchPhase::Start => {
            events.push(Event::PointerMoved(pos));
            events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        }
        TouchPhase::Move => events.push(Event::PointerMoved(pos)),
        TouchPhase::End | TouchPhase::Cancel => {
            events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            events.push(Event::PointerGone);
        }
    }
}

fn click_at(h: &mut Harness, pos: egui::Pos2) {
    h.input_mut()
        .events
        .extend([Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    h.run_steps(1);
    h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

#[test]
fn dragging_the_touch_range_grip_resizes_the_selected_range() {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("selection.set", json!({"range": "B2:C3", "active": "B2"})).unwrap();
    let mut h = harness(session);
    let start = {
        let app = h.state();
        let sheet = app.session.active().unwrap().wb.active().unwrap();
        app.grid.geo.as_ref().unwrap().screen_cell_rect(sheet, CellRef::parse("C3").unwrap()).right_bottom()
    };
    let end = {
        let app = h.state();
        let sheet = app.session.active().unwrap().wb.active().unwrap();
        app.grid.geo.as_ref().unwrap().screen_cell_rect(sheet, CellRef::parse("E5").unwrap()).center()
    };
    touch(&mut h, TouchPhase::Start, start);
    h.run_steps(1);
    for step in 1..=4 {
        touch(&mut h, TouchPhase::Move, start + (end - start) * (step as f32 / 4.0));
        h.run_steps(1);
    }
    touch(&mut h, TouchPhase::End, end);
    h.run_steps(2);

    let selection = &h.state().session.active().unwrap().selection;
    assert_eq!(selection.current(), RangeRef::new(CellRef::parse("B2").unwrap(), CellRef::parse("E5").unwrap()));
    assert_eq!(selection.active, CellRef::parse("E5").unwrap());
    assert!(!h.state().grid.touch_pan);
}

#[test]
fn paste_popover_waits_for_confirmation_and_pastes_the_real_clipboard() {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("cell.set", json!({"cell": "A1", "input": "copied"})).unwrap();
    session.execute("cell.set", json!({"cell": "D4", "input": "keep"})).unwrap();
    session.execute("selection.set", json!({"cell": "D4"})).unwrap();
    let mut h = harness(session);
    h.state_mut().run("selection.set", json!({"cell": "A1"})).unwrap();
    h.state_mut().run("edit.copy", json!({})).unwrap();
    h.state_mut().run("selection.set", json!({"cell": "D4"})).unwrap();
    h.state_mut().grid.touch_ui = true;
    h.run_steps(2);
    let paste_button = h.query_all_by_role_and_label(Role::Button, "Paste").last().unwrap().rect().center();
    click_at(&mut h, paste_button);
    assert!(h.state().grid.paste_popover);

    assert_eq!(h.state().session.active().and_then(|d| d.wb.active().map(|s| s.value(CellRef::parse("D4").unwrap()))), Some(Value::from("keep")));
    let back = h.get_by_role_and_label(Role::Button, "< Paste").rect().center();
    click_at(&mut h, back);
    assert!(!h.state().grid.paste_popover);
    assert_eq!(h.state().session.active().and_then(|d| d.wb.active().map(|s| s.value(CellRef::parse("D4").unwrap()))), Some(Value::from("keep")));

    let paste = h.query_all_by_role_and_label(Role::Button, "Paste").last().unwrap().rect().center();
    click_at(&mut h, paste);
    assert!(h.state().grid.paste_popover);
    let confirm = h.query_all_by_role_and_label(Role::Button, "Paste").last().unwrap().rect().center();
    click_at(&mut h, confirm);
    assert!(!h.state().grid.paste_popover);
    assert_eq!(h.state().session.active().and_then(|d| d.wb.active().map(|s| s.value(CellRef::parse("D4").unwrap()))), Some(Value::from("copied")));
}
