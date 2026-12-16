use crate::TICK;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct SimulationClock {
    debt: Duration,
    tick: u64,
    elapsed: Duration,
    work: Duration,
    slow: u64,
}

impl SimulationClock {
    /// Cap work per frame while retaining outstanding simulation time.
    pub fn advance(&mut self, delta: Duration, budget: u32, mut step: impl FnMut(u64)) -> u32 {
        self.debt = self.debt.saturating_add(delta);
        self.elapsed = self.elapsed.saturating_add(delta);
        let mut completed = 0;
        while self.debt >= TICK && completed < budget {
            let start = Instant::now();
            step(self.tick);
            let cost = start.elapsed();
            self.work += cost;
            self.slow += u64::from(cost > TICK);
            self.debt -= TICK;
            self.tick += 1;
            completed += 1;
        }
        completed
    }

    pub fn tps(&self) -> Option<f64> {
        (!self.elapsed.is_zero()).then(|| self.tick as f64 / self.elapsed.as_secs_f64())
    }

    pub fn mspt(&self) -> Option<f64> {
        (self.tick != 0).then(|| self.work.as_secs_f64() * 1000.0 / self.tick as f64)
    }

    pub fn overruns(&self) -> u64 {
        self.slow
    }

    pub fn backlog(&self) -> Duration {
        self.debt
    }
}

#[test]
fn irregular_frames_keep_tick_order() {
    let mut clock = SimulationClock::default();
    assert_eq!(clock.mspt(), None);
    assert_eq!(clock.tps(), None);
    let mut ticks = Vec::new();
    for ms in [49, 2, 80, 19, 850] {
        clock.advance(Duration::from_millis(ms), 3, |i| ticks.push(i));
    }
    assert_eq!(ticks.len(), 6);
    assert_eq!(clock.backlog(), TICK * 14);
    clock.advance(Duration::ZERO, 20, |i| ticks.push(i));
    assert_eq!(ticks, (0..20).collect::<Vec<_>>());
    assert_eq!(clock.tps(), Some(20.0));
    assert_eq!(clock.backlog(), Duration::ZERO);
}
