use serde_derive::{Deserialize, Serialize};

/// A JSON file that appends an existing (and usually empty) LGB.
///
/// These can only add gathering points for now.
#[derive(Deserialize, Serialize, PartialEq, Debug, Clone)]
pub struct Timeline {
    /// Which action is used for the auto-attack. Index into the Action Excel sheet.
    pub autoattack_action_id: u32,
    /// Whether the timeline always plays.
    pub timeline_always_plays: bool,
    /// The timeline points.
    pub timepoints: Vec<Timepoint>,
    /// A series of actions (to play in sequence) on death.
    #[serde(default)]
    pub on_death: Vec<TimepointData>,
    /// Scales all the damage this enemy deals, in percent (100 when missing).
    /// Some enemies hit softer than others of the same level in retail, like Lost Lambs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_percent: Option<u32>,
}

impl Timeline {
    /// Duration of the entire timeline in seconds.
    pub fn duration(&self) -> i32 {
        let mut duration = 0;
        for point in &self.timepoints {
            duration = duration.max(point.time);
        }

        duration
    }

    /// Where the timeline is after `seconds` seconds. The timeline loops: a point at time T
    /// happens at T, T + duration, T + 2 * duration... A point at time 0 only happens once, at the start.
    pub fn position_at(&self, seconds: i64) -> i32 {
        let duration = self.duration() as i64;
        if seconds <= 0 || duration <= 0 {
            return seconds.max(0) as i32;
        }
        ((seconds - 1).rem_euclid(duration) + 1) as i32
    }

    /// Returns all points happening at the specified time, if any.
    pub fn points_at(&self, point: i32) -> Vec<&Timepoint> {
        self.timepoints.iter().filter(|x| x.time == point).collect()
    }
}

/// Represents a point on the timeline.
#[derive(Deserialize, Serialize, PartialEq, Debug, Clone)]
pub struct Timepoint {
    pub time: i32,
    pub data: TimepointData,
}

#[derive(Deserialize, Serialize, PartialEq, Debug, Clone)]
#[serde(tag = "type")]
pub enum TimepointData {
    /// Represents doing an action.
    #[serde(rename = "action")]
    Action {
        /// Index into the Action Excel sheet.
        action_id: u32,
    },
    /// Animates timelines for the gimmick this actor is bound to, such as Giant Clams.
    #[serde(rename = "timeline_state")]
    TimelineState { states: Vec<u32> },
    /// Changes the invulnerability state of this NPC.
    #[serde(rename = "invulnerability")]
    Invulnerability { invulnerable: bool },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_example() {
        let json =
            std::fs::read_to_string("../resources/data/tests/example_timeline.json").unwrap();
        let timeline: Timeline = serde_json::from_str(&json).unwrap();

        assert_eq!(
            timeline,
            Timeline {
                autoattack_action_id: 872,
                timeline_always_plays: false,
                on_death: Vec::default(),
                damage_percent: None,
                timepoints: vec![Timepoint {
                    time: 20,
                    data: TimepointData::Action { action_id: 872 }
                }]
            }
        );
    }

    fn timeline(times: &[i32]) -> Timeline {
        Timeline {
            autoattack_action_id: 870,
            timeline_always_plays: false,
            timepoints: times
                .iter()
                .map(|time| Timepoint {
                    time: *time,
                    data: TimepointData::Action { action_id: 1 },
                })
                .collect(),
            on_death: Vec::new(),
            damage_percent: None,
        }
    }

    fn fired(timeline: &Timeline, until: i64) -> Vec<i64> {
        (0..=until)
            .filter(|seconds| {
                !timeline
                    .points_at(timeline.position_at(*seconds))
                    .is_empty()
            })
            .collect()
    }

    #[test]
    fn single_point_repeats_every_duration() {
        assert_eq!(fired(&timeline(&[8]), 40), vec![8, 16, 24, 32, 40]);
    }

    #[test]
    fn several_points_all_repeat() {
        assert_eq!(
            fired(&timeline(&[12, 24]), 72),
            vec![12, 24, 36, 48, 60, 72]
        );
        assert_eq!(fired(&timeline(&[7, 17]), 34), vec![7, 17, 24, 34]);
    }

    #[test]
    fn all_timelines_parse() {
        for entry in std::fs::read_dir("../resources/timelines").unwrap() {
            let path = entry.unwrap().path();
            let json = std::fs::read_to_string(&path).unwrap();
            let timeline: Result<Timeline, _> = serde_json::from_str(&json);
            assert!(timeline.is_ok(), "{}: {:?}", path.display(), timeline.err());
        }
    }
}
