const VOLUME: usize = 16 * 16 * 16;

#[derive(Clone)]
pub struct Section {
    palette: Vec<u32>,
    words: Vec<u64>,
    bits: usize,
}

impl Section {
    pub fn filled(state: u32) -> Self {
        Self {
            palette: vec![state],
            words: Vec::new(),
            bits: 0,
        }
    }

    fn index([x, y, z]: [u8; 3]) -> Option<usize> {
        if x.max(y).max(z) >= 16 {
            return None;
        }
        Some(((y as usize) << 8) | ((z as usize) << 4) | x as usize)
    }

    fn read(&self, index: usize) -> usize {
        if self.bits == 0 {
            return 0;
        }
        let stride = 64 / self.bits;
        let shift = index % stride * self.bits;
        ((self.words[index / stride] >> shift) & ((1 << self.bits) - 1)) as usize
    }

    fn write(&mut self, index: usize, code: usize) {
        let stride = 64 / self.bits;
        let shift = index % stride * self.bits;
        let word = &mut self.words[index / stride];
        let mask = ((1_u64 << self.bits) - 1) << shift;
        *word = (*word & !mask) | ((code as u64) << shift);
    }

    pub fn get(&self, pos: [u8; 3]) -> Option<u32> {
        Some(self.palette[self.read(Self::index(pos)?)])
    }

    /// Return the previous state. No allocation for writes of existing states.
    pub fn set(&mut self, pos: [u8; 3], state: u32) -> Option<u32> {
        let index = Self::index(pos)?;
        let old = self.palette[self.read(index)];
        if old == state {
            return Some(old);
        }
        let code = match self.palette.iter().position(|&s| s == state) {
            Some(code) => code,
            None => {
                if self.palette.len() >= VOLUME {
                    let mut replacement = Self::filled(state);
                    for i in 0..VOLUME {
                        if i != index {
                            let p = [(i % 16) as u8, (i >> 8) as u8, ((i >> 4) % 16) as u8];
                            replacement.set(p, self.palette[self.read(i)]);
                        }
                    }
                    *self = replacement;
                    return Some(old);
                }
                let code = self.palette.len();
                if code == 1 << self.bits {
                    let bits = self.bits + 1;
                    let mut wider = Self {
                        bits,
                        words: vec![0; VOLUME.div_ceil(64 / bits)],
                        palette: Vec::new(),
                    };
                    for i in 0..VOLUME {
                        wider.write(i, self.read(i));
                    }
                    self.bits = bits;
                    self.words = wider.words;
                }
                self.palette.push(state);
                code
            }
        };
        self.write(index, code);
        Some(old)
    }
}

#[test]
fn palette_growth_preserves_neighbors() {
    let mut section = Section::filled(42);
    assert!(section.words.is_empty());
    assert_eq!(section.set([16, 0, 0], 2), None);
    for y in 0..16 {
        for z in 0..16 {
            for x in 0..16 {
                let p = [x, y, z];
                let id = Section::index(p).unwrap() as u32;
                assert_eq!(section.set(p, id), Some(42));
            }
        }
    }
    assert_eq!(section.set([15, 15, 15], 5000), Some(4095));
    for i in 0..4095 {
        assert_eq!(section.palette[section.read(i)], i as u32);
    }
    assert_eq!(section.get([15, 15, 15]), Some(5000));
}
