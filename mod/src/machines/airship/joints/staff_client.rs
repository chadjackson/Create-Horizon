//! The client's half of the Creative Physics Staff (`staff.rs`, `docs`: its tooltip's four conditions): with the staff in
//! the main hand, a right click at a ship ("Toggle dragging"), a left click ("locked in place"), and while dragging the
//! wheel and the mouse with the rotate key held (Tab unless rebound: "Physics Staff Rotate Mode"). Each is taken from
//! the game and told to the server, which decides.
//!
//! A click aimed at no ship is the game's own, unless the player drags one: then it lets go (or locks) wherever they aim.
//! The server says whether the player is dragging ([`rules::STAFF_NEWS`]) once a second while they do; a client that
//! hears nothing for three seconds takes the wheel and the mouse back.

use std::sync::{Mutex, MutexGuard, PoisonError};

use create_kinetics::rules::airship_joints::{self as rules, STAFF, StaffMessage};
use create_kinetics::rules::nixie_tube::look_vector;

use crate::compat::{Adapter, Host};

/// The key mapping, registered by this mod (`lib.rs`).
pub const ROTATE_KEY: &str = "rotate_mode";
pub const ROTATE_LABEL: &str = "simulated.keyinfo.rotate_mode";
/// The mod's id, which owns the key mapping.
const MOD: &str = crate::MOD_ID;
/// Client ticks a drag is believed without hearing of it again.
const BELIEVED: u32 = 60;

struct Client {
    /// Client ticks left of being told of a drag.
    dragging: u32,
    /// The mouse's move with the rotate key held, not sent yet.
    turned: [f64; 2],
}

static CLIENT: Mutex<Client> = Mutex::new(Client { dragging: 0, turned: [0.0; 2] });

fn client() -> MutexGuard<'static, Client> {
    CLIENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn dragging() -> bool {
    client().dragging > 0
}

/// `net_from_server` on [`rules::STAFF_NEWS`].
pub(super) fn told(data: &[u8]) {
    let mut c = client();
    c.dragging = if data.first() == Some(&1) { BELIEVED } else { 0 };
    if c.dragging == 0 {
        c.turned = [0.0; 2];
    }
}

fn holds_staff(host: &dyn mod_api::ClientHost) -> bool {
    host.camera_entity()
        .and_then(|entity| host.living(entity))
        .and_then(|living| living.equipment(host, mod_api::EquipmentSlot::MainHand))
        .is_some_and(|stack| *stack.item().id(host) == *STAFF)
}

/// Whether the crosshair is on a ship the staff reaches, nearer than the block or entity the game aims at.
fn aims_at_ship(host: &dyn mod_api::ClientHost) -> bool {
    if !crate::solid::registry::client_any() {
        return false;
    }
    let Some((eye, yaw, pitch)) = crate::compat::client::view(host) else { return false };
    let aimed = crate::machines::structure_click::aimed_distance(host, eye);
    let reach = aimed.unwrap_or(rules::STAFF_MAX).min(rules::STAFF_MAX);
    crate::solid::client::click_ray(eye, look_vector(yaw, pitch), reach).is_some_and(|hit| {
        host.level(host.dimension()).and_then(|level| level.block_state(host, hit.controller.into())).is_some_and(|state| {
            *state.block().id(host) == *super::super::ANCHOR
        })
    })
}

fn send(host: &mut dyn mod_api::ClientHost, message: StaffMessage) {
    let mut adapter = Adapter::ClientMut(host);
    let _ = Host::net_send_to_server(&mut adapter, rules::STAFF_CHANNEL, &message.encode());
}

/// `interaction_key_mapping_triggered`: a click with the staff. A held button does nothing more, and reaches no block.
pub fn click(
    host: &mut dyn mod_api::ClientHost,
    event: &mut mod_api::InteractionKeyMappingTriggeredEvent,
) -> mod_api::Flow {
    let message = match event.key {
        mod_api::InteractionKey::Use => StaffMessage::Drag,
        mod_api::InteractionKey::Attack => StaffMessage::Lock,
        _ => return mod_api::Flow::Continue,
    };
    if !holds_staff(&*host) || !(dragging() || aims_at_ship(&*host)) {
        return mod_api::Flow::Continue;
    }
    let press = event.attempt == mod_api::InteractionAttempt::Press;
    event.swing_hand = press;
    if press && event.hand == mod_api::Hand::Main {
        send(host, message);
    }
    mod_api::Flow::Cancel
}

/// `mouse_scrolling`: while dragging the wheel is the staff's, not the hotbar's.
pub fn scrolled(host: &mut dyn mod_api::ClientHost, event: &mut mod_api::MouseScrollingEvent) -> mod_api::Flow {
    if event.scroll[1] == 0.0 || !dragging() || !host.playing() || !holds_staff(&*host) {
        return mod_api::Flow::Continue;
    }
    send(host, StaffMessage::Scroll(event.scroll[1] as f32));
    mod_api::Flow::Cancel
}

/// `player_turn`: with the rotate key held while dragging, the mouse turns the ship and not the view.
pub fn turned(host: &dyn mod_api::ClientHost, event: &mut mod_api::PlayerTurnEvent) -> mod_api::Flow {
    if !dragging() || !host.is_down(MOD, ROTATE_KEY) || !holds_staff(host) {
        return mod_api::Flow::Continue;
    }
    let mut c = client();
    c.turned[0] += event.xo;
    c.turned[1] += event.yo;
    mod_api::Flow::Cancel
}

/// Each client tick: the mouse's move goes to the server at once.
pub fn client_tick(host: &mut dyn mod_api::ClientHost) {
    let turned = {
        let mut c = client();
        if c.dragging == 0 {
            return;
        }
        c.dragging -= 1;
        std::mem::take(&mut c.turned)
    };
    if turned != [0.0; 2] {
        send(host, StaffMessage::Turn(turned[0] as f32, turned[1] as f32));
    }
}
