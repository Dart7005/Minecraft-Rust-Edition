use crate::section::Section;
use crate::Core;
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Face {
    pub position: [u8; 3],
    pub normal: [i8; 3],
    pub material: u32,
}

impl Core {
    /// Opaque unit cells only. Boundary samples come from adjacent sections.
    pub fn visible_faces(
        &self,
        section: &Section,
        opaque: impl Fn(u32) -> bool + Sync,
        boundary: impl Fn([i8; 3]) -> bool + Sync,
    ) -> Vec<Face> {
        let slices: Vec<_> = self.pool.install(|| {
            (0..16_u8)
                .into_par_iter()
                .map(|y| {
                    let mut faces = Vec::new();
                    for z in 0..16 {
                        for x in 0..16 {
                            let position = [x, y, z];
                            let material = section.get(position).unwrap();
                            if !opaque(material) {
                                continue;
                            }
                            for axis in 0..3 {
                                for sign in [-1, 1] {
                                    let mut neighbor = position.map(|v| v as i8);
                                    neighbor[axis] += sign;
                                    let hidden = match section.get(neighbor.map(|v| v as u8)) {
                                        Some(state) => opaque(state),
                                        None => boundary(neighbor),
                                    };
                                    if !hidden {
                                        let mut normal = [0; 3];
                                        normal[axis] = sign;
                                        faces.push(Face {
                                            position,
                                            normal,
                                            material,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    faces
                })
                .collect()
        });
        slices.into_iter().flatten().collect()
    }
}

#[test]
fn shared_faces_and_seams_are_hidden() {
    let core = Core::new(2).unwrap();
    let mut section = Section::filled(0);
    let solid = |id| id != 0;
    assert!(core.visible_faces(&section, solid, |_| false).is_empty());
    section.set([0, 0, 0], 1);
    section.set([1, 0, 0], 2);
    let faces = core.visible_faces(&section, solid, |_| false);
    assert_eq!(faces.len(), 10);
    let one = Core::new(1).unwrap();
    assert_eq!(faces, one.visible_faces(&section, solid, |_| false));
    let full = Section::filled(1);
    let outer = core.visible_faces(&full, solid, |p| p[0] == -1);
    assert_eq!(outer.len(), 5 * 16 * 16);
    assert!(outer.iter().all(|face| face.normal != [-1, 0, 0]));
}
