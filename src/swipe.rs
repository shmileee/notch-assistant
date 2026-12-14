//! A sideways two-finger swipe on the trackpad that switches between two lists.
//!
//! Once a gesture has moved `AXIS` points it picks its axis: sideways is the swipe's, up and
//! down is handed to the list under the pointer to scroll. A swipe switches after `REACH` points
//! and uses up the rest of the gesture and its momentum, so one swipe switches once.

use rune::{GesturePhase, WheelEvent};

const AXIS: f32 = 6.0;
const REACH: f32 = 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Swipe {
    /// Between gestures. A mouse wheel never leaves it: it has no gestures to tell one swipe
    /// from the next.
    #[default]
    Idle,
    /// Fingers down, and how far they've moved while that's too little to tell the axis.
    Began(f32, f32),
    Scroll,
    /// How far it has gone.
    Sideways(f32),
    Switched,
    /// A sideways swipe ended; its momentum follows.
    Coasting,
}

/// The fingers' direction, with natural scrolling: `Left` goes to the next list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flip { Left, Right }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Not the swipe's: let the list scroll.
    Pass,
    Take,
    Switch(Flip),
    /// The gesture turned out to scroll up or down: hand it, this event included, to the list.
    GiveBack,
}

impl Swipe {
    pub fn step(&mut self, e: &WheelEvent) -> Use {
        if e.momentum {
            return if *self == Swipe::Coasting { Use::Take } else { Use::Pass };
        }
        match e.phase {
            GesturePhase::Began => *self = Swipe::Began(0.0, 0.0),
            GesturePhase::Ended => {
                let held = matches!(self, Swipe::Began(..) | Swipe::Sideways(_) | Swipe::Switched);
                *self = if matches!(self, Swipe::Sideways(_) | Swipe::Switched) { Swipe::Coasting } else { Swipe::Idle };
                return if held { Use::Take } else { Use::Pass };
            }
            GesturePhase::Moved => {}
        }
        match *self {
            Swipe::Began(dx, dy) => {
                let (dx, dy) = (dx + e.dx, dy + e.dy);
                if dx.abs() + dy.abs() < AXIS {
                    *self = Swipe::Began(dx, dy);
                } else if dx.abs() > dy.abs() {
                    *self = Swipe::Sideways(dx);
                } else {
                    *self = Swipe::Scroll;
                    return Use::GiveBack;
                }
            }
            Swipe::Sideways(dx) => *self = Swipe::Sideways(dx + e.dx),
            _ => {}
        }
        match *self {
            Swipe::Sideways(dx) if dx.abs() >= REACH => {
                *self = Swipe::Switched;
                Use::Switch(if dx < 0.0 { Flip::Left } else { Flip::Right })
            }
            Swipe::Began(..) | Swipe::Sideways(_) | Swipe::Switched => Use::Take,
            _ => Use::Pass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Use::*;

    fn wheel(dx: f32, dy: f32, phase: GesturePhase) -> WheelEvent { WheelEvent::new(dx, dy).phase(phase) }

    /// A whole trackpad gesture: fingers down, the moves, fingers up.
    fn gesture(s: &mut Swipe, moves: &[(f32, f32)]) -> Vec<Use> {
        let mut out = vec![s.step(&wheel(0.0, 0.0, GesturePhase::Began))];
        out.extend(moves.iter().map(|&(dx, dy)| s.step(&wheel(dx, dy, GesturePhase::Moved))));
        out.push(s.step(&wheel(0.0, 0.0, GesturePhase::Ended)));
        out
    }

    fn momentum(dx: f32, dy: f32) -> WheelEvent { wheel(dx, dy, GesturePhase::Moved).momentum(true) }

    #[test]
    fn a_sideways_swipe_switches_once_and_uses_up_its_momentum() {
        let mut s = Swipe::default();
        let steps = gesture(&mut s, &[(-1.0, 0.0), (-2.0, -0.5), (-30.0, 2.0), (-40.0, 0.0), (-40.0, 0.0), (50.0, 0.0)]);
        assert_eq!(steps, [Take, Take, Take, Take, Switch(Flip::Left), Take, Take, Take]);
        assert_eq!(s.step(&momentum(-40.0, 0.0)), Take);
        assert_eq!(gesture(&mut s, &[(70.0, 0.0)])[1], Switch(Flip::Right), "the next swipe switches back");
    }

    #[test]
    fn an_up_and_down_scroll_is_handed_to_the_list_even_when_it_drifts_sideways() {
        let mut s = Swipe::default();
        assert_eq!(gesture(&mut s, &[(-2.0, 0.0), (1.0, -20.0), (-80.0, -5.0)]), [Take, Take, GiveBack, Pass, Pass],
            "a first small move sideways doesn't decide it");
        assert_eq!(s.step(&momentum(0.0, -30.0)), Pass);
    }

    #[test]
    fn a_short_swipe_switches_nothing() {
        assert!(!gesture(&mut Swipe::default(), &[(-30.0, 0.0)]).iter().any(|u| matches!(u, Switch(_))));
    }

    #[test]
    fn a_wheel_without_gestures_is_never_a_swipe_even_right_after_one() {
        assert_eq!(Swipe::default().step(&WheelEvent::new(-200.0, 0.0)), Pass);
        let mut s = Swipe::default();
        gesture(&mut s, &[(-80.0, 0.0)]);
        assert_eq!(s.step(&wheel(-200.0, 0.0, GesturePhase::Moved)), Pass);
        assert_eq!(s.step(&wheel(0.0, -40.0, GesturePhase::Moved)), Pass);
    }
}
