//! One value for each output, addressed by its kind.

use super::output::OutputKind;

/// A value kept separately for the stream and the recording output.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PerOutput<T> {
    stream: T,
    record: T,
}

impl<T> PerOutput<T> {
    pub(crate) const fn new(stream: T, record: T) -> Self {
        Self { stream, record }
    }

    pub(crate) const fn get(&self, kind: OutputKind) -> &T {
        match kind {
            OutputKind::Stream => &self.stream,
            OutputKind::Record => &self.record,
        }
    }

    pub(crate) fn get_mut(&mut self, kind: OutputKind) -> &mut T {
        match kind {
            OutputKind::Stream => &mut self.stream,
            OutputKind::Record => &mut self.record,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_addresses_its_own_value() {
        let mut values = PerOutput::<u8>::default();
        *values.get_mut(OutputKind::Stream) = 1;
        *values.get_mut(OutputKind::Record) = 2;
        assert_eq!(*values.get(OutputKind::Stream), 1);
        assert_eq!(*values.get(OutputKind::Record), 2);
    }

    #[test]
    fn new_places_each_value_under_its_kind() {
        let values = PerOutput::new("stream", "record");
        assert_eq!(*values.get(OutputKind::Stream), "stream");
        assert_eq!(*values.get(OutputKind::Record), "record");
    }
}
