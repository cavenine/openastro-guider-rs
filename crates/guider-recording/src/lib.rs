//! In-memory capture and deterministic open-loop replay. A replay creates a
//! fresh session and compares decisions without executing any hardware effects.
use guider_session::{Config, Input, Output, Session};

pub struct Entry {
    pub ms: u64,
    pub input: Input,
    pub outputs: Vec<Output>,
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
    pub output_index: usize,
    pub ms: u64,
    pub expected: Option<Output>,
    pub actual: Option<Output>,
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
    pub fn step(&mut self, ms: u64, input: Input) -> &[Output] {
        let outputs = self.session.step(ms, input.clone());
        self.tape.entries.push(Entry { ms, input, outputs });
        &self.tape.entries.last().unwrap().outputs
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
            for output_index in 0..actual.len().max(entry.outputs.len()) {
                let expected = entry.outputs.get(output_index);
                let observed = actual.get(output_index);
                if expected != observed {
                    return Err(Box::new(Difference {
                        input_index,
                        output_index,
                        ms: entry.ms,
                        expected: expected.cloned(),
                        actual: observed.cloned(),
                    }));
                }
            }
        }
        Ok(())
    }
}
