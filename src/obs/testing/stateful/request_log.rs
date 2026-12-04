//! What a [`StatefulObs`](super::StatefulObs) received, for a test to read
//! back in the typed vocabulary.

use super::Request;

/// Every request the server received, in arrival order.
#[derive(Debug, Default)]
pub(crate) struct RequestLog(Vec<String>);

impl RequestLog {
    pub(super) fn record(&mut self, name: &str) {
        self.0.push(name.to_owned());
    }

    pub(crate) fn count(&self, request: Request) -> usize {
        let name = request.wire_name();
        self.0.iter().filter(|received| *received == name).count()
    }

    /// The received requests of the given types, in arrival order.
    pub(crate) fn matching(&self, kinds: &[Request]) -> Vec<Request> {
        self.0
            .iter()
            .filter_map(|received| Request::from_wire(received))
            .filter(|request| kinds.contains(request))
            .collect()
    }
}
