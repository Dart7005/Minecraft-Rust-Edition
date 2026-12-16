use glam::IVec3;
use std::collections::VecDeque;

pub struct Lights {
    // Separate skylight and emitted light, in world coordinates across section borders.
    levels: Vec<[u8; 2]>,
}

fn index(p: IVec3) -> Option<usize> {
    if (0..48).contains(&p.x) && (0..48).contains(&p.z) && (0..16).contains(&p.y) {
        Some((p.y * 48 * 48 + p.z * 48 + p.x) as usize)
    } else {
        None
    }
}

impl Lights {
    pub fn bake(at: impl Fn(IVec3) -> u32) -> Self {
        let mut levels = vec![[0u8; 2]; 48 * 48 * 16];
        let mut queue = VecDeque::new();
        for x in 0..48 {
            for z in 0..48 {
                let mut open = true;
                for y in (0..16).rev() {
                    let p = IVec3::new(x, y, z);
                    let material = at(p);
                    open &= material == 0;
                    if open || material == 4 {
                        let channel = usize::from(!open);
                        levels[index(p).unwrap()][channel] = 15;
                        queue.push_back((p, channel));
                    }
                }
            }
        }
        while let Some((p, channel)) = queue.pop_front() {
            let next = levels[index(p).unwrap()][channel] - 1;
            if next == 0 {
                continue;
            }
            for offset in [
                IVec3::X,
                -IVec3::X,
                IVec3::Y,
                -IVec3::Y,
                IVec3::Z,
                -IVec3::Z,
            ] {
                let neighbor = p + offset;
                if let Some(i) = index(neighbor) {
                    if levels[i][channel] < next && at(neighbor) == 0 {
                        levels[i][channel] = next;
                        queue.push_back((neighbor, channel));
                    }
                }
            }
        }
        Self { levels }
    }

    pub fn sample(&self, p: IVec3) -> [f32; 2] {
        let l = index(p).map_or([15, 0], |i| self.levels[i]);
        l.map(|v| v as f32 / 15.)
    }
}

#[test]
fn light_crosses_seams_and_stops_at_opaque_wall() {
    let lamp = IVec3::new(15, 4, 8);
    let lights = Lights::bake(|p| {
        if p == lamp {
            4
        } else if p.x == 17 || p == lamp + IVec3::Y * 3 {
            1
        } else {
            0
        }
    });
    assert_eq!(lights.sample(lamp + IVec3::X), [1., 14. / 15.]);
    assert_eq!(lights.sample(lamp + IVec3::X * 3)[1], 0.);
    assert!(lights.sample(lamp + IVec3::Y)[0] < 1.);
}
