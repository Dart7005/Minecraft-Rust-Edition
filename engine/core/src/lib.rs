pub mod clock;
pub mod mesh;
pub mod section;

use rayon::prelude::*;
use std::time::{Duration, Instant};

pub const TICK: Duration = Duration::from_millis(50);

pub struct Core {
    pool: rayon::ThreadPool,
    pub logical: usize,
    pub physical: usize,
}

pub struct Task {
    pub after: Vec<usize>,
    pub priority: u8,
}

impl Core {
    pub fn new(limit: usize) -> Result<Self, rayon::ThreadPoolBuildError> {
        let logical = num_cpus::get();
        let physical = num_cpus::get_physical();
        let automatic = logical.saturating_sub(1).max(1);
        let workers = if limit == 0 {
            automatic
        } else {
            limit.min(logical)
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .thread_name(|i| format!("worker-{i}"))
            .build()?;
        Ok(Self {
            pool,
            logical,
            physical,
        })
    }

    pub fn workers(&self) -> usize {
        self.pool.current_num_threads()
    }

    // Validate the entire graph before running any user code.
    pub fn run<F>(&self, tasks: &[Task], execute: F) -> Result<Duration, &'static str>
    where
        F: Fn(usize) + Sync,
    {
        let start = Instant::now();
        let mut pending = vec![0; tasks.len()];
        let mut next = vec![Vec::new(); tasks.len()];
        for (i, task) in tasks.iter().enumerate() {
            pending[i] = task.after.len();
            for &dep in &task.after {
                next.get_mut(dep).ok_or("missing dependency")?.push(i);
            }
        }
        let mut ready: Vec<_> = (0..tasks.len()).filter(|&i| pending[i] == 0).collect();
        let mut batches = Vec::new();
        let mut count = 0;
        while !ready.is_empty() {
            ready.sort_by_key(|&i| std::cmp::Reverse(tasks[i].priority));
            let batch = std::mem::take(&mut ready);
            count += batch.len();
            for &i in &batch {
                for &j in &next[i] {
                    pending[j] -= 1;
                    if pending[j] == 0 {
                        ready.push(j);
                    }
                }
            }
            batches.push(batch);
        }
        if count != tasks.len() {
            return Err("dependency cycle");
        }
        for batch in batches {
            self.pool
                .install(|| batch.into_par_iter().for_each(&execute));
        }
        Ok(start.elapsed())
    }

    pub fn measure(&self, jobs: usize) -> (Duration, u64) {
        let start = Instant::now();
        let sum = self.pool.install(|| {
            (0..jobs)
                .into_par_iter()
                .map(|i| {
                    let mut n = i as u64;
                    for _ in 0..4096 {
                        n = n.wrapping_mul(6364136223846793005).wrapping_add(1);
                    }
                    n
                })
                .reduce(|| 0, u64::wrapping_add)
        });
        (start.elapsed(), sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    fn task(after: Vec<usize>) -> Task {
        Task { after, priority: 1 }
    }

    #[test]
    fn joins_and_rejects_bad_graphs() {
        let core = Core::new(2).unwrap();
        let count = AtomicUsize::new(0);
        let graph = [task(vec![]), task(vec![]), task(vec![0, 1])];
        core.run(&graph, |i| {
            if i == 2 {
                assert_eq!(count.load(SeqCst), 2);
            }
            count.fetch_add(1, SeqCst);
        })
        .unwrap();
        assert_eq!(count.load(SeqCst), 3);
        for dep in [0, 1] {
            assert!(core.run(&[task(vec![dep])], |_| panic!()).is_err());
        }
    }

    #[test]
    fn stable_across_pool_sizes() {
        let one = Core::new(1).unwrap();
        let auto = Core::new(0).unwrap();
        assert_eq!(one.workers(), 1);
        assert!(auto.workers() <= auto.logical);
        assert_eq!(one.measure(128).1, auto.measure(128).1);
    }
}
