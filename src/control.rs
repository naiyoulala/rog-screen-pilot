use crate::monitor::{self, Detection, DisplayControl, Level, SETTINGS, Setting};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

pub type Readings = [Option<Level>; 2];

#[derive(Debug)]
pub enum Reply {
    Snapshot(u64, Result<Readings, Detection>),
    Confirmed(Change, Option<Level>, bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub setting: Setting,
    pub percent: u32,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum Request {
    Refresh(u64),
    Adjust(Change),
    Finish,
}

pub fn start(replies: async_channel::Sender<Reply>) -> Sender<Request> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("DDC-CI".into())
        .spawn(move || run(rx, replies, monitor::connect))
        .expect("DDC/CI worker");
    tx
}

fn run<M: DisplayControl>(
    rx: mpsc::Receiver<Request>,
    replies: async_channel::Sender<Reply>,
    connect: impl Fn() -> Result<M, Detection>,
) {
    let mut monitor = None;
    let mut levels = [None; 2];
    let mut next = None;
    let mut pending: Option<(Change, bool)> = None;
    loop {
        // A brief pause during a drag also triggers verification, e.g. on lost capture.
        let request = next.take().or_else(|| {
            if pending.is_some() {
                rx.recv_timeout(Duration::from_millis(160))
                    .ok()
                    .or(Some(Request::Finish))
            } else {
                rx.recv().ok()
            }
        });
        let Some(request) = request else { break };
        if let Some((change, ok)) = pending.take()
            && !matches!(request, Request::Adjust(new) if new.setting == change.setting)
        {
            let i = change.setting as usize;
            let actual = monitor.as_ref().and_then(|m: &M| m.read(change.setting));
            let matches =
                ok && actual.is_some_and(|level| level.current == level.raw(change.percent));
            levels[i] = actual;
            let _ = replies.send_blocking(Reply::Confirmed(change, actual, matches));
        }
        match request {
            Request::Refresh(id) => {
                monitor = None;
                levels = [None; 2];
                let snapshot = connect().map(|m| {
                    levels = SETTINGS.map(|s| m.read(s));
                    monitor = Some(m);
                    levels
                });
                let _ = replies.send_blocking(Reply::Snapshot(id, snapshot));
            }
            Request::Adjust(mut change) => {
                // Collapse moves only up to a release, refresh or change of slider.
                while let Ok(queued) = rx.try_recv() {
                    match queued {
                        Request::Adjust(later) if later.setting == change.setting => change = later,
                        other => {
                            next = Some(other);
                            break;
                        }
                    }
                }
                let ok = monitor
                    .as_ref()
                    .zip(levels[change.setting as usize])
                    .is_some_and(|(m, level)| m.write(change.setting, level, change.percent));
                pending = Some((change, ok));
            }
            Request::Finish => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Setting::*;
    use std::cell::{Cell, RefCell};

    struct Simulated<'a> {
        values: Cell<[u32; 2]>,
        writes: &'a RefCell<Vec<(Setting, u32)>>,
    }

    impl DisplayControl for Simulated<'_> {
        fn read(&self, setting: Setting) -> Option<Level> {
            Some(Level {
                min: 0,
                max: 100,
                current: self.values.get()[setting as usize],
            })
        }
        fn write(&self, setting: Setting, _: Level, percent: u32) -> bool {
            self.writes.borrow_mut().push((setting, percent));
            // Simulate a firmware mode that silently ignores contrast writes.
            if setting == Brightness {
                let mut state = self.values.get();
                state[setting as usize] = percent;
                self.values.set(state);
            }
            true
        }
    }

    fn drag(setting: Setting, percent: u32, revision: u64) -> Request {
        Request::Adjust(Change {
            setting,
            percent,
            revision,
        })
    }

    #[test]
    fn drag_coalesces_and_verifies_both_controls() {
        let (tx, rx) = mpsc::channel();
        let (send, recv) = async_channel::unbounded();
        let writes = RefCell::new(vec![]);
        for req in [
            Request::Refresh(1),
            drag(Brightness, 20, 2),
            drag(Brightness, 43, 3),
            drag(Brightness, 44, 4),
            Request::Finish,
            drag(Contrast, 60, 5),
            Request::Finish,
        ] {
            tx.send(req).unwrap();
        }
        drop(tx);
        run(rx, send, || {
            Ok(Simulated {
                values: Cell::new([30, 80]),
                writes: &writes,
            })
        });
        assert_eq!(*writes.borrow(), vec![(Brightness, 44), (Contrast, 60)]);
        assert!(matches!(recv.try_recv(), Ok(Reply::Snapshot(1, Ok(_)))));
        assert!(matches!(
            recv.try_recv(),
            Ok(Reply::Confirmed(
                Change { revision: 4, .. },
                Some(Level { current: 44, .. }),
                true
            ))
        ));
        assert!(matches!(
            recv.try_recv(),
            Ok(Reply::Confirmed(
                Change { revision: 5, .. },
                Some(Level { current: 80, .. }),
                false
            ))
        ));
        assert!(recv.try_recv().is_err());
    }

    #[test]
    fn disconnect_clears_previous_device() {
        let (tx, rx) = mpsc::channel();
        let (send, recv) = async_channel::unbounded();
        let writes = RefCell::new(vec![]);
        for req in [
            Request::Refresh(1),
            Request::Refresh(2),
            drag(Brightness, 42, 3),
            Request::Finish,
        ] {
            tx.send(req).unwrap();
        }
        drop(tx);
        let first = Cell::new(true);
        run(rx, send, || {
            if first.replace(false) {
                Ok(Simulated {
                    values: Cell::new([30, 80]),
                    writes: &writes,
                })
            } else {
                Err(Detection::Missing)
            }
        });
        assert!(writes.borrow().is_empty());
        assert!(matches!(recv.try_recv(), Ok(Reply::Snapshot(1, Ok(_)))));
        assert!(matches!(
            recv.try_recv(),
            Ok(Reply::Snapshot(2, Err(Detection::Missing)))
        ));
        assert!(matches!(
            recv.try_recv(),
            Ok(Reply::Confirmed(_, None, false))
        ));
    }
}
