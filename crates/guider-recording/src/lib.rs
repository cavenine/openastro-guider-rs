//! In-memory capture and deterministic open-loop replay. A replay creates a
//! fresh session and compares decisions without executing any hardware effects.
use guider_session::{Config, Input, Session, Step};

pub struct Entry {
    pub ms: u64,
    pub input: Input,
    pub step: Step,
}
pub struct Recording {
    pub initial: Config,
    pub entries: Vec<Entry>,
}
pub struct Recorder {
    session: Session,
    tape: Recording,
}
#[derive(Debug)]
pub struct Difference {
    pub input_index: usize,
    pub event_index: Option<usize>,
    pub ms: u64,
    pub expected: Step,
    pub actual: Step,
}
impl Recorder {
    pub fn new(initial: Config) -> Self {
        Self {
            session: Session::new(initial),
            tape: Recording {
                initial,
                entries: vec![],
            },
        }
    }
    pub fn step(&mut self, ms: u64, input: Input) -> &Step {
        let step = self.session.step(ms, input.clone());
        self.tape.entries.push(Entry { ms, input, step });
        &self.tape.entries.last().unwrap().step
    }
    pub fn finish(self) -> Recording {
        self.tape
    }
}
impl Recording {
    /// Check all events and effects in emission order, including silent inputs.
    pub fn verify(&self) -> Result<(), Box<Difference>> {
        let mut session = Session::new(self.initial);
        for (input_index, entry) in self.entries.iter().enumerate() {
            let actual = session.step(entry.ms, entry.input.clone());
            let expected = &entry.step;
            if *expected != actual {
                let event_index = (0..expected.events.len().max(actual.events.len()))
                    .find(|&i| expected.events.get(i) != actual.events.get(i));
                return Err(Box::new(Difference {
                    input_index,
                    event_index,
                    ms: entry.ms,
                    expected: expected.clone(),
                    actual,
                }));
            }
        }
        Ok(())
    }
}
