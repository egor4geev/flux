use crate::agents::model::session::{AfterRead, History, HistoryState};

impl History {
    pub(in crate::agents::model::session) fn new(state: HistoryState) -> Self {
        Self {
            state,
            loads: 0,
            start: false,
            inputs: Vec::new(),
            waiters: Vec::new(),
        }
    }

    /// On disk → reading: whether a read starts now.
    pub(in crate::agents::model::session) fn begin_read(&mut self) -> bool {
        let begin = self.state == HistoryState::OnDisk;
        if begin {
            self.state = HistoryState::Reading;
        }
        begin
    }

    /// The read ended (well or not): in memory; what waited for it is handed back.
    pub(in crate::agents::model::session) fn finish_read(&mut self) -> AfterRead {
        self.state = HistoryState::InMemory;
        self.loads += 1;
        AfterRead {
            start: std::mem::take(&mut self.start),
            inputs: std::mem::take(&mut self.inputs),
            waiters: std::mem::take(&mut self.waiters),
        }
    }

    /// Something waits for the read.
    pub(in crate::agents::model::session) fn has_waiting(&self) -> bool {
        self.start || !self.inputs.is_empty()
    }
}
