//! What "Sync now" does. Every member in the movie works this out for
//! themselves from the same picture of the room, so the rules must leave
//! everyone together and in the same play state whatever state they start in.

/// Beyond this gap, people jump instead of waiting.
pub const JUMP_GAP: f64 = 10.0;
/// Closer than this counts as the same spot.
const CLOSE: f64 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Seconds into the movie, right now.
    pub position: f64,
    pub paused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Already where we should be, and in the right play state.
    Stay,
    /// Make sure we are playing; the others are waiting for us or with us.
    Play,
    /// Pause for this many seconds, then play: the others catch up meanwhile.
    Hold(f64),
    /// Everyone is paused: move to this position and stay paused.
    LineUp(f64),
    /// Too far apart to wait: go to this position, then play or stay paused.
    Jump { to: f64, play: bool },
}

/// What `me` should do, given where everyone else in the movie is.
///
/// - Everyone paused: line up on whoever is furthest behind.
/// - Someone playing: everyone ends up playing. Whoever is ahead of the one
///   furthest behind waits out exactly their lead; nobody is sped up or
///   slowed down. This also brings a paused member back into the movie.
/// - More than `JUMP_GAP` apart: everyone jumps to whoever is furthest along.
pub fn decide(me: Spot, others: &[Spot]) -> Step {
    let all = || std::iter::once(&me).chain(others);
    let behind = all().map(|s| s.position).fold(f64::INFINITY, f64::min);
    let ahead = all().map(|s| s.position).fold(f64::NEG_INFINITY, f64::max);
    let someone_plays = all().any(|s| !s.paused);
    let lead = me.position - behind;

    if ahead - behind > JUMP_GAP {
        return Step::Jump { to: ahead, play: someone_plays };
    }
    if !someone_plays {
        return if lead > CLOSE { Step::LineUp(behind) } else { Step::Stay };
    }
    if lead > CLOSE {
        Step::Hold(lead)
    } else if me.paused {
        Step::Play
    } else {
        Step::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Apply everyone's own decision and run the clock until all holds are
    /// over. Returns where each member ends up.
    fn settle(room: &[Spot]) -> Vec<Spot> {
        let steps: Vec<Step> = (0..room.len())
            .map(|i| {
                let others: Vec<Spot> = room.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, s)| *s).collect();
                decide(room[i], &others)
            })
            .collect();
        let longest = steps.iter().map(|s| if let Step::Hold(lead) = s { *lead } else { 0.0 }).fold(0.0, f64::max);
        room.iter()
            .zip(&steps)
            .map(|(spot, step)| match *step {
                Step::Stay => Spot { position: spot.position + if spot.paused { 0.0 } else { longest }, paused: spot.paused },
                Step::Play => Spot { position: spot.position + longest, paused: false },
                Step::Hold(lead) => Spot { position: spot.position + (longest - lead), paused: false },
                Step::LineUp(to) => Spot { position: to, paused: true },
                Step::Jump { to, play } => Spot { position: to, paused: !play },
            })
            .collect()
    }

    fn together(room: &[Spot]) -> bool {
        let lo = room.iter().map(|s| s.position).fold(f64::INFINITY, f64::min);
        let hi = room.iter().map(|s| s.position).fold(f64::NEG_INFINITY, f64::max);
        hi - lo < 0.2 && room.iter().all(|s| s.paused == room[0].paused)
    }

    fn spot(position: f64, paused: bool) -> Spot {
        Spot { position, paused }
    }

    #[test]
    fn every_mix_of_playing_and_paused_ends_together() {
        let cases: Vec<Vec<Spot>> = vec![
            // both playing, a few seconds apart
            vec![spot(100.0, false), spot(103.6, false)],
            // one paused behind, one playing ahead (the late joiner who kept playing)
            vec![spot(100.0, true), spot(104.0, false)],
            // one paused ahead, one playing behind
            vec![spot(104.0, true), spot(100.0, false)],
            // three people, mixed
            vec![spot(100.0, false), spot(102.0, true), spot(105.5, false)],
            // everyone paused at different spots
            vec![spot(100.0, true), spot(101.0, true), spot(103.0, true)],
            // same spot, different play state
            vec![spot(100.0, true), spot(100.05, false)],
            // far apart: someone joined late
            vec![spot(0.0, false), spot(1800.0, false)],
            vec![spot(0.0, true), spot(1800.0, true)],
        ];
        for room in cases {
            let after = settle(&room);
            assert!(together(&after), "{room:?} ended as {after:?}");
        }
    }

    #[test]
    fn only_the_ones_ahead_wait_and_nobody_is_moved_when_playing() {
        let behind = spot(100.0, false);
        let ahead = spot(103.0, false);
        assert_eq!(decide(behind, &[ahead]), Step::Stay);
        assert_eq!(decide(ahead, &[behind]), Step::Hold(3.0));
        // A paused member who is behind simply starts playing.
        assert_eq!(decide(spot(100.0, true), &[ahead]), Step::Play);
        // All paused stays paused.
        assert_eq!(decide(spot(103.0, true), &[spot(100.0, true)]), Step::LineUp(100.0));
    }
}
