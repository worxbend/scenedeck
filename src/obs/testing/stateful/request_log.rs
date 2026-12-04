//! What a [`StatefulObs`](super::StatefulObs) received, for a test to read
//! back in the typed vocabulary.

use serde_json::Value;

use super::Request;
use crate::obs::testing::wire;

/// Every request the server received, with its request data, in arrival
/// order.
#[derive(Debug, Default)]
pub(crate) struct RequestLog(Vec<(String, Value)>);

impl RequestLog {
    pub(super) fn record(&mut self, name: &str, frame: &Value) {
        self.0
            .push((name.to_owned(), wire::request_data(frame).clone()));
    }

    pub(crate) fn count(&self, request: Request) -> usize {
        let name = request.wire_name();
        self.0
            .iter()
            .filter(|(received, _)| received == name)
            .count()
    }

    /// The received requests of the given types, in arrival order.
    pub(crate) fn matching(&self, kinds: &[Request]) -> Vec<Request> {
        self.0
            .iter()
            .filter_map(|(received, _)| Request::from_wire(received))
            .filter(|request| kinds.contains(request))
            .collect()
    }

    /// The request data of every received request of type `request`, in
    /// arrival order.
    pub(crate) fn data(&self, request: Request) -> Vec<&Value> {
        let name = request.wire_name();
        self.0
            .iter()
            .filter(|(received, _)| received == name)
            .map(|(_, data)| data)
            .collect()
    }
}
