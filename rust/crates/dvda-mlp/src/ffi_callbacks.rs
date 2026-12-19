//! Validated, synchronous access to foreign callbacks.

type ReadCallback<'a> = Box<dyn FnMut(&mut [i32], usize) -> Result<usize, ()> + 'a>;
type WriteCallback<'a> = Box<dyn FnMut(&[u8]) -> Result<(), ()> + 'a>;

pub(crate) struct Reader<'a> {
    read: ReadCallback<'a>,
    channels: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn from_closure(
        channels: usize,
        read: impl FnMut(&mut [i32], usize) -> Result<usize, ()> + 'a,
    ) -> Self {
        assert!((1..=6).contains(&channels));
        Self {
            read: Box::new(read),
            channels,
        }
    }

    pub(crate) fn read(&mut self, buffer: &mut [i32], capacity: usize) -> Result<usize, ()> {
        if capacity == 0 || capacity > buffer.len() / self.channels {
            return Err(());
        }
        let received = (self.read)(buffer, capacity)?;
        if received > capacity {
            Err(())
        } else {
            Ok(received)
        }
    }
}

pub(crate) struct Writer<'a> {
    write: WriteCallback<'a>,
}

impl<'a> Writer<'a> {
    pub(crate) fn from_closure(write: impl FnMut(&[u8]) -> Result<(), ()> + 'a) -> Self {
        Self {
            write: Box::new(write),
        }
    }

    pub(crate) fn write(&mut self, bytes: &[u8]) -> Result<(), ()> {
        (self.write)(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn reader_checks_capacity_before_call_and_count_after_call() {
        let calls = Cell::new(0usize);
        let count = Cell::new(1usize);
        let status = Cell::new(0i32);
        let mut buffer = [0; 6];
        let mut reader = Reader::from_closure(3, |_, _| {
            calls.set(calls.get() + 1);
            if status.get() == 0 {
                Ok(count.get())
            } else {
                Err(())
            }
        });
        assert_eq!(reader.read(&mut buffer, 0), Err(()));
        assert_eq!(reader.read(&mut buffer, 3), Err(()));
        assert_eq!(reader.read(&mut buffer, usize::MAX), Err(()));
        assert_eq!(calls.get(), 0);
        assert_eq!(reader.read(&mut buffer, 2), Ok(1));
        for value in [3, usize::MAX] {
            count.set(value);
            assert_eq!(reader.read(&mut buffer, 2), Err(()));
        }
        count.set(0);
        assert_eq!(reader.read(&mut buffer, 2), Ok(0));
        count.set(2);
        status.set(-1);
        assert_eq!(reader.read(&mut buffer, 2), Err(()));
    }

    #[test]
    fn writer_accepts_empty_slices_and_propagates_failure() {
        let calls = Cell::new(0usize);
        let status = Cell::new(0i32);
        let mut writer = Writer::from_closure(|_| {
            calls.set(calls.get() + 1);
            if status.get() == 0 { Ok(()) } else { Err(()) }
        });
        assert_eq!(writer.write(&[]), Ok(()));
        status.set(-1);
        assert_eq!(writer.write(&[1, 2]), Err(()));
        assert_eq!(calls.get(), 2);
    }
}
