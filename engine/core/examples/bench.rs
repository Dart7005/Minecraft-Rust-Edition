use native_core::Core;

fn main() {
    for limit in [1, 0] {
        let pool = Core::new(limit).unwrap();
        let (_, expected) = pool.measure(32768);
        let mut times = Vec::new();
        for _ in 0..7 {
            let (elapsed, sum) = pool.measure(32768);
            assert_eq!(sum, expected);
            times.push(elapsed.as_micros());
        }
        times.sort_unstable();
        println!(
            "workers={} median_us={} checksum={expected:016x}",
            pool.workers(),
            times[3]
        );
    }
}
