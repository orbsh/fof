//! V2-5 overlay slot model tests.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use fof::{OverlayEvent, OverlayKind, OverlaySlot};

#[test]
fn overlay_slots_carry_anchor_and_identity_and_events_echo_slot() {
    let mut slot = OverlaySlot::new("tooltip:r1", OverlayKind::Tooltip, (120.0, 80.0));
    slot.data_anchor = Some((1.0, 2.0));
    slot.row_id = Some("r1".to_string());
    slot.series = Some("east".to_string());
    assert_eq!(slot.kind, OverlayKind::Tooltip);
    assert_eq!(slot.anchor, (120.0, 80.0));
    assert_eq!(slot.row_id.as_deref(), Some("r1"));
    let mut event = OverlayEvent::new("tooltip:r1", "click");
    event.row_id = Some("r1".to_string());
    assert_eq!(event.slot_id, "tooltip:r1");
    assert_eq!(event.kind, "click");
    assert_eq!(
        OverlayKind::Custom("image".to_string()),
        OverlayKind::Custom("image".to_string())
    );
}
