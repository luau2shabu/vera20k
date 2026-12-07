//! Phobos `ExtendedAircraftMissions`: the Area Guard that keeps an aircraft
//! over its post.
//!
//! Retail `AircraftClass::Mission_AreaGuard @ 0x0041A940` sends an aircraft
//! at its flight level straight back to its airfield
//! (`aircraft::guard_mission`). With `[General] ExtendedAircraftMissions=yes`
//! (or the AircraftType's own key), Phobos' hooks in
//! `src/Ext/Aircraft/Hooks.cpp` instead:
//! - `AircraftClass_Mission_AreaGuard` (`0x0041A96C`, `0x0041A982`): with
//!   ammunition, a due targeting timer and a target near the post
//!   (`TargetAndEstimateDamage(post, Area)`), queue Attack; otherwise circle
//!   the post ([`hover_destination`]). Out of ammunition it enters idle mode
//!   (back to its dock to rearm). Without a post and a destination it enters
//!   idle mode too.
//! - `AircraftClass_Mission_Guard_StartAreaGuard` (`0x0041A5C7`): an armed
//!   aircraft holding a post and ammunition flies back to it on Area Guard,
//!   so a rearmed aircraft returns to guard.
//! - `AircraftClass_Mission_Attack_ContinueFlyToDestination` (`0x00418CD1`):
//!   when the target is gone, an aircraft holding a post goes back to it on
//!   Area Guard instead of going home.
//! - `AircraftClass_SetArchiveTarget_Wrapper` (`0x0041AB09`..`0x0041ACB9`):
//!   `Assign_Destination` no longer overwrites the post with the dock.
//!
//! None applies to a team member, an unarmed aircraft, an airstrike plane
//! (`+0x294`) or a spawned one (`IsALoaner`). The `SmoothMoving`,
//! `EarlyDescend`, `RearApproach`, `FastScramble` and `UnlandDamage` parts,
//! the attack-move and waypoint parts and the guard-range leash in
//! `AircraftClass_Update_UnlandableDamage` are not ported.

use crate::rules::object_type::ObjectType;
use crate::rules::ruleset::RuleSet;

/// Whether Phobos' extended missions apply to aircraft type `object`: Phobos
/// plays and the type's `ExtendedAircraftMissions=` (default `[General]`'s)
/// is set.
pub(crate) fn applies(rules: &RuleSet, object: &ObjectType) -> bool {
    rules.phobos()
        && object
            .extended_aircraft_missions
            .unwrap_or(rules.general.extended_aircraft_missions)
}

/// Phobos `GetTurningRadius`: the type's `Speed` over the body facing's turn
/// rate in radians per frame (`PrimaryFacing.ROT.Raw x 2pi / 65536`); 0 for a
/// rate that does not turn.
pub(crate) fn turning_radius(speed: i32, rot_raw: u16) -> i32 {
    const EPSILON: f64 = 1e-10;
    let radians = f64::from(rot_raw as i16).abs() * std::f64::consts::TAU / 65536.0;
    if radians > EPSILON {
        (f64::from(speed) / radians) as i32
    } else {
        0
    }
}

/// Phobos' `hoverOverArchive`: where an aircraft at `location` heads to
/// circle `post`. It flies sideways toward the post by `radius` (clockwise
/// when `clockwise`), the step stretched fourfold so it never slows down.
/// The second answer is Phobos' `IsLocked`: inside the circle.
pub(crate) fn hover_destination(
    post: [i32; 3],
    location: [i32; 3],
    radius: i32,
    clockwise: bool,
) -> ([i32; 3], bool) {
    let dx = f64::from(post[0].wrapping_sub(location[0]));
    let dy = f64::from(post[1].wrapping_sub(location[1]));
    let distance = (dx * dx + dy * dy).sqrt().max(1.0);
    let signed = if clockwise { radius } else { radius.wrapping_neg() };
    let ratio = f64::from(signed) / distance;
    let side_x =
        (f64::from(post[0]) - ratio * f64::from(location[1].wrapping_sub(post[1]))) as i32;
    let side_y =
        (f64::from(post[1]) + ratio * f64::from(location[0].wrapping_sub(post[0]))) as i32;
    let x = side_x
        .wrapping_sub(location[0])
        .wrapping_mul(4)
        .wrapping_add(location[0]);
    let y = side_y
        .wrapping_sub(location[1])
        .wrapping_mul(4)
        .wrapping_add(location[1]);
    ([x, y, post[2]], distance < f64::from(radius))
}

/// Phobos' random hovering direction: `(LastFireBulletFrame + UniqueID) & 1`.
pub(crate) fn hovers_clockwise(last_fire_frame: i64, id: u64) -> bool {
    (last_fire_frame.wrapping_add(id as i64) & 1) != 0
}

#[cfg(all(test, tests_sim_a_b))]
mod tests {
    use super::*;

    #[test]
    fn a_still_facing_has_no_radius() {
        assert_eq!(turning_radius(40, 0), 0);
    }

    #[test]
    fn radius_is_speed_over_radians_per_frame() {
        // ROT=5 writes the raw rate 5 << 8.
        let raw = 5u16 << 8;
        let radians = f64::from(raw) * std::f64::consts::TAU / 65536.0;
        assert_eq!(turning_radius(40, raw), (40.0 / radians) as i32);
    }

    #[test]
    fn far_from_the_post_it_heads_for_it() {
        let (destination, locked) = hover_destination([10_000, 0, 0], [0, 0, 0], 300, true);
        assert!(!locked);
        // Four times the step toward a point beside the post.
        assert_eq!(destination[0], 40_000);
        assert!(destination[1].abs() <= 4 * 300);
    }

    #[test]
    fn inside_the_circle_it_is_locked_and_turns_sideways() {
        let (destination, locked) = hover_destination([0, 0, 50], [100, 0, 0], 300, true);
        assert!(locked);
        assert_eq!(destination[2], 50);
        assert_ne!(destination[1], 0);
        let (other, _) = hover_destination([0, 0, 50], [100, 0, 0], 300, false);
        assert_eq!(other[1].signum(), -destination[1].signum());
    }
}
