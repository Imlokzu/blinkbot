//! A pending player never owns the visible surface or audible output.
use super::mpv::MpvSnapshot;
use std::time::{Duration, Instant};

pub trait StandbyPlayer {
    fn snapshot(&self) -> MpvSnapshot;
    fn frame_serial(&self) -> u64;
    fn synchronize(&self, position: f64, live: &MpvSnapshot) -> Result<(), String>;
}

pub struct Handover<P> {
    pub player: P,
    started: Instant,
    synchronized: Option<u64>,
}
pub enum Progress<P> {
    Waiting(Handover<P>),
    Ready(P),
    Failed(String),
}
impl<P: StandbyPlayer> Handover<P> {
    pub fn new(player: P) -> Self {
        Self {
            player,
            started: Instant::now(),
            synchronized: None,
        }
    }
    pub fn poll(mut self, live: &MpvSnapshot) -> Progress<P> {
        let snap = self.player.snapshot();
        if let Some(error) = snap.error {
            return Progress::Failed(error);
        }
        if self.started.elapsed() > Duration::from_secs(20) {
            return Progress::Failed("mpv playback: standby synchronization timed out".into());
        }
        let serial = self.player.frame_serial();
        if serial == 0 || snap.buffering || snap.seeking {
            return Progress::Waiting(self);
        }
        if let Some(before) = self.synchronized {
            if serial <= before {
                return Progress::Waiting(self);
            }
            if (snap.position_secs - live.position_secs).abs() <= 0.15 && snap.paused == live.paused
            {
                return Progress::Ready(self.player);
            }
        }
        // Decode at the live clock, not at the position sampled before networking.
        let target = live.position_secs + if live.paused { 0.0 } else { 0.08 * live.speed };
        if let Err(error) = self.player.synchronize(target, live) {
            return Progress::Failed(error);
        }
        self.synchronized = Some(serial);
        Progress::Waiting(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    struct Fake {
        snap: RefCell<MpvSnapshot>,
        frame: Cell<u64>,
        drops: Rc<Cell<u32>>,
        seeks: Cell<u32>,
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            self.drops.set(self.drops.get() + 1);
        }
    }
    impl StandbyPlayer for Fake {
        fn snapshot(&self) -> MpvSnapshot {
            self.snap.borrow().clone()
        }
        fn frame_serial(&self) -> u64 {
            self.frame.get()
        }
        fn synchronize(&self, position: f64, live: &MpvSnapshot) -> Result<(), String> {
            self.seeks.set(self.seeks.get() + 1);
            let mut s = self.snap.borrow_mut();
            s.position_secs = position;
            s.paused = live.paused;
            Ok(())
        }
    }
    fn fake(drops: Rc<Cell<u32>>) -> Fake {
        Fake {
            snap: RefCell::new(MpvSnapshot::default()),
            frame: Cell::new(0),
            drops,
            seeks: Cell::new(0),
        }
    }
    #[test]
    fn ready_requires_a_post_seek_frame_at_the_live_clock() {
        let drops = Rc::new(Cell::new(0));
        let mut live = MpvSnapshot::default();
        live.position_secs = 40.0;
        let pending = Handover::new(fake(drops.clone()));
        let Progress::Waiting(pending) = pending.poll(&live) else {
            panic!("not decoded")
        };
        pending.player.frame.set(1);
        let Progress::Waiting(pending) = pending.poll(&live) else {
            panic!("must synchronize")
        };
        assert_eq!(pending.player.seeks.get(), 1);
        let Progress::Waiting(pending) = pending.poll(&live) else {
            panic!("old frame cannot swap")
        };
        pending.player.frame.set(2);
        live.position_secs = 40.1;
        let Progress::Ready(player) = pending.poll(&live) else {
            panic!("new frame is synchronized")
        };
        assert_eq!(drops.get(), 0);
        drop(player);
        assert_eq!(drops.get(), 1);
    }
    #[test]
    fn failed_player_is_freed_without_touching_live_player() {
        let drops = Rc::new(Cell::new(0));
        let p = fake(drops.clone());
        p.snap.borrow_mut().error = Some("network".into());
        assert!(matches!(
            Handover::new(p).poll(&MpvSnapshot::default()),
            Progress::Failed(_)
        ));
        assert_eq!(drops.get(), 1);
    }
    #[test]
    fn replacing_pending_request_and_leaving_screen_destroy_standby() {
        let drops = Rc::new(Cell::new(0));
        let mut pending = Some(Handover::new(fake(drops.clone())));
        assert!(pending.is_some());
        pending.replace(Handover::new(fake(drops.clone())));
        assert_eq!(drops.get(), 1);
        drop(pending.take());
        assert_eq!(drops.get(), 2);
        assert!(pending.is_none());
    }
    #[test]
    fn buffering_and_seeking_never_promote_a_stale_frame() {
        let drops = Rc::new(Cell::new(0));
        let p = fake(drops);
        p.frame.set(1);
        p.snap.borrow_mut().buffering = true;
        let Progress::Waiting(pending) = Handover::new(p).poll(&MpvSnapshot::default()) else {
            panic!()
        };
        assert_eq!(pending.player.seeks.get(), 0);
    }
}
