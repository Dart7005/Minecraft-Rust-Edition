use glam::{IVec3, Vec3};
use native_core::{section::Section, Core, Task};
use std::sync::OnceLock;
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    material: u32,
    lighting: [f32; 3],
}

pub struct Scene {
    pub texture: Option<image::RgbaImage>,
    pub fallback: bool,
    cells: Vec<OnceLock<Section>>,
    pub mesh: Vec<Vec<Vertex>>,
    pub millis: f32,
}

fn block(x: i32, y: i32, z: i32) -> u32 {
    let a = (x - 24).abs();
    let b = (z - 24).abs();
    let h = 2 + ((a - 6).max(0) / 4) + ((b - 9).max(0) / 5);
    if y < h {
        return 1;
    }
    if y == h {
        return if a <= 2 || (b < 3 && a < 9) { 2 } else { 3 };
    }
    // Terracotta gate and suspended lantern.
    if (18..=21).contains(&z)
        && ((y == 10 && a <= 6) || (y == 11 && a <= 4 && (19..=20).contains(&z)))
    {
        return if y == 10 { 6 } else { 5 };
    }
    if z == 20 || z == 19 {
        if (a == 4 && y <= 9) || (a <= 5 && y == 9) || (a == 3 && y == 8) {
            return if y == 9 { 5 } else { 1 };
        }
        if a == 0 && (7..=8).contains(&y) {
            return 4;
        }
    }
    if a == 3 && z % 6 == 0 && y <= 4 {
        return if y == 4 { 4 } else { 1 };
    }
    for (cx, cz) in [
        (16, 25),
        (33, 29),
        (15, 15),
        (35, 16),
        (10, 32),
        (29, 10),
        (40, 22),
        (8, 18),
    ] {
        let d = (x - cx).abs() + (z - cz).abs();
        if d == 0 && y < 8 {
            return 5;
        }
        if (7..=10).contains(&y) && d <= 3 - (y - 8).abs() {
            return if cx % 2 == 0 { 6 } else { 7 };
        }
    }
    0
}

impl Scene {
    fn at(&self, p: IVec3) -> u32 {
        if !(0..48).contains(&p.x) || !(0..48).contains(&p.z) || !(0..16).contains(&p.y) {
            return 0;
        }
        let i = (p.x / 16 + 3 * (p.z / 16)) as usize;
        self.cells[i]
            .get()
            .unwrap()
            .get([(p.x % 16) as u8, p.y as u8, (p.z % 16) as u8])
            .unwrap()
    }
    pub fn build(limit: usize) -> Result<Self, String> {
        let core = Core::new(limit).map_err(|e| e.to_string())?;
        let start = Instant::now();
        let mut scene = Self {
            texture: None,
            fallback: false,
            cells: (0..9).map(|_| OnceLock::new()).collect(),
            mesh: vec![],
            millis: 0.0,
        };
        let meshes: Vec<OnceLock<Vec<Vertex>>> = (0..9).map(|_| OnceLock::new()).collect();
        let lights = OnceLock::new();
        let tasks: Vec<_> = (0..19)
            .map(|i| Task {
                after: match i {
                    0..=8 => vec![],
                    9 => (0..9).collect(),
                    _ => vec![9],
                },
                priority: u8::from(i == 4 || i == 14),
            })
            .collect();
        core.run(&tasks, |job| {
            if job == 9 {
                lights.get_or_init(|| crate::light::Lights::bake(|p| scene.at(p)));
                return;
            }
            let i = if job < 9 { job } else { job - 10 };
            let base = IVec3::new((i % 3) as i32 * 16, 0, (i / 3) as i32 * 16);
            if job < 9 {
                let mut s = Section::filled(0);
                for x in 0..16 {
                    for z in 0..16 {
                        for y in 0..16 {
                            let id = block(base.x + x, y, base.z + z);
                            if id != 0 {
                                s.set([x as u8, y as u8, z as u8], id);
                            }
                        }
                    }
                }
                scene.cells[i].set(s).ok().unwrap();
            } else {
                let faces = core.visible_faces(
                    scene.cells[i].get().unwrap(),
                    |id| id != 0,
                    |p| scene.at(base + IVec3::from_array(p.map(i32::from))) != 0,
                );
                let mut mesh = Vec::with_capacity(faces.len() * 6);
                for face in faces {
                    let n = Vec3::from_array(face.normal.map(f32::from));
                    let u = if n.y != 0.0 { Vec3::X } else { Vec3::Y };
                    let v = n.cross(u);
                    let center = base.as_vec3()
                        + Vec3::from_array(face.position.map(f32::from))
                        + Vec3::splat(0.5)
                        + n * 0.5;
                    for (a, b) in [
                        (-1., -1.),
                        (1., -1.),
                        (1., 1.),
                        (-1., -1.),
                        (1., 1.),
                        (-1., 1.),
                    ] {
                        let air = (center + n * 0.5).floor().as_ivec3();
                        let [sky, emission] = lights.get().unwrap().sample(air);
                        let du = (u * a).as_ivec3();
                        let dv = (v * b).as_ivec3();
                        let sides =
                            u8::from(scene.at(air + du) != 0) + u8::from(scene.at(air + dv) != 0);
                        let occlusion = if sides == 2 {
                            3
                        } else {
                            sides + u8::from(scene.at(air + du + dv) != 0)
                        };
                        mesh.push(Vertex {
                            lighting: [sky, emission, 1. - 0.16 * occlusion as f32],
                            position: (center + (u * a + v * b) * 0.5).to_array(),
                            normal: n.to_array(),
                            material: face.material,
                        });
                    }
                }
                meshes[i].set(mesh).ok().unwrap();
            }
        })?;
        scene.mesh = meshes
            .into_iter()
            .map(|m| m.into_inner().unwrap())
            .collect();
        scene.millis = start.elapsed().as_secs_f32() * 1000.;
        Ok(scene)
    }
    fn blocked(&self, pos: Vec3) -> bool {
        let min = (pos - Vec3::new(0.29, 0., 0.29)).floor().as_ivec3();
        let max = (pos + Vec3::new(0.29, 1.79, 0.29)).floor().as_ivec3();
        if min.x < 0 || min.z < 0 || max.x >= 48 || max.z >= 48 {
            return true;
        }
        for x in min.x..=max.x {
            for y in min.y..=max.y {
                for z in min.z..=max.z {
                    if self.at(IVec3::new(x, y, z)) != 0 {
                        return true;
                    }
                }
            }
        }
        false
    }
}

pub struct Player {
    pub pos: Vec3,
    pub prev: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub keys: [bool; 4],
    pub jump: bool,
    speed: f32,
    grounded: bool,
}

impl Default for Player {
    fn default() -> Self {
        let pos = Vec3::new(24.5, 3., 34.5);
        Self {
            pos,
            prev: pos,
            yaw: 0.,
            pitch: 0.155,
            keys: [false; 4],
            jump: false,
            speed: 0.,
            grounded: true,
        }
    }
}

impl Player {
    pub fn direction(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(
            s * self.pitch.cos(),
            self.pitch.sin(),
            -c * self.pitch.cos(),
        )
    }
    pub fn tick(&mut self, world: &Scene) {
        self.prev = self.pos;
        let (s, c) = self.yaw.sin_cos();
        let [w, a, b, d] = self.keys.map(|v| u8::from(v) as f32);
        let movement = (Vec3::new(s, 0., -c) * (w - b) + Vec3::new(c, 0., s) * (d - a))
            .normalize_or_zero()
            * 0.23;
        if self.jump && self.grounded {
            self.speed = 8.5
        }
        self.jump = false;
        self.grounded = false;
        self.speed = (self.speed - 1.1).max(-20.);
        for delta in [
            Vec3::X * movement.x,
            Vec3::Z * movement.z,
            Vec3::Y * self.speed * 0.05,
        ] {
            if world.blocked(self.pos + delta) {
                let (mut lo, mut hi) = (0., 1.);
                for _ in 0..12 {
                    let t = (lo + hi) * 0.5;
                    if world.blocked(self.pos + delta * t) {
                        hi = t
                    } else {
                        lo = t
                    }
                }
                self.pos += delta * lo;
                if delta.y != 0. {
                    self.grounded = delta.y < 0.;
                    self.speed = 0.;
                }
            } else {
                self.pos += delta
            }
        }
    }
}

#[test]
fn jump_lands_and_mesh_matches_world() {
    let scene = Scene::build(2).unwrap();
    let mut p = Player::default();
    let y = p.pos.y;
    p.jump = true;
    p.tick(&scene);
    assert!(p.pos.y > y);
    for _ in 0..24 {
        p.tick(&scene)
    }
    assert!((p.pos.y - y).abs() < 0.001);
    assert_eq!(scene.mesh.len(), 9);
    assert!(scene
        .mesh
        .iter()
        .all(|section| !section.is_empty() && section.len() % 3 == 0));
    for tri in scene
        .mesh
        .iter()
        .flat_map(|section| section.as_chunks::<3>().0)
    {
        let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(tri[i].position));
        let n = Vec3::from_array(tri[0].normal);
        assert_eq!((b - a).cross(c - a), n);
        let center = (a + b + c) / 3.;
        assert_eq!(scene.at((center + n * 0.1).floor().as_ivec3()), 0);
        assert_ne!(scene.at((center - n * 0.1).floor().as_ivec3()), 0);
    }
}

#[test]
fn wall_collision_and_diagonal_speed() {
    let world = Scene::build(1).unwrap();
    let mut player = Player {
        keys: [true, false, false, true],
        ..Default::default()
    };
    player.tick(&world);
    assert!((player.pos.distance(player.prev) - 0.23).abs() < 0.001);
    player.pos = Vec3::new(24.5, 3., 30.5);
    player.keys = [false, false, false, true];
    for _ in 0..40 {
        player.tick(&world);
    }
    assert!((player.pos.x - 26.71).abs() < 0.001);
    assert!(!world.blocked(player.pos));
    player.keys = [true, false, false, true];
    player.tick(&world);
    assert!(player.pos.z < 30.5);
}
