//! What Lilo did: every task, how it ended, how long it took and how much of the
//! model it used. For the Activity page.

use serde::{Deserialize, Serialize};

use crate::store;

const FILE: &str = "activity.json";
const KEEP: usize = 2000;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Task {
    /// Milliseconds since 1970, so it also says when.
    pub id: i64,
    pub text: String,
    /// "done", "failed" or "stopped".
    pub end: String,
    pub seconds: f64,
    /// Empty when no model was needed.
    pub model: String,
    /// Tokens, as far as the model reported them.
    pub read: u64,
    pub written: u64,
}

pub fn load() -> Vec<Task> {
    store::load(FILE)
}

pub fn add(task: Task) {
    store::change(FILE, |tasks: &mut Vec<Task>| {
        tasks.push(Task { id: chrono::Local::now().timestamp_millis(), ..task });
        let extra = tasks.len().saturating_sub(KEEP);
        tasks.drain(..extra);
    });
}

pub fn clear() {
    store::save(FILE, &Vec::<Task>::new());
}
