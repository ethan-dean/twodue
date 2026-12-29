const INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const MULTIPLIER_FIRST: u64 = 0xBF58_476D_1CE4_E5B9;
const MULTIPLIER_SECOND: u64 = 0x94D0_49BB_1331_11EB;

#[derive(Clone, Debug)]
pub struct Random {
    state: u64,
}

pub const fn mix_pure(value: u64) -> u64 {
    let value = (value ^ (value >> 30)).wrapping_mul(MULTIPLIER_FIRST);
    let value = (value ^ (value >> 27)).wrapping_mul(MULTIPLIER_SECOND);
    value ^ (value >> 31)
}

impl Random {
    pub const fn new(seed: u64) -> Self {
        Self {
            state: mix_pure(seed ^ INCREMENT),
        }
    }

    pub const fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(INCREMENT);
        mix_pure(self.state)
    }

    pub const fn fork(&mut self) -> Self {
        Self::new(self.next())
    }

    pub fn below(&mut self, limit: u64) -> u64 {
        assert!(limit > 0);
        self.next() % limit
    }

    pub fn between(&mut self, low: i64, high: i64) -> i64 {
        assert!(low <= high);
        let span = u64::try_from(high - low).expect("the span is positive") + 1;
        low + i64::try_from(self.below(span)).expect("the span fits")
    }

    pub fn chance(&mut self, percent: u64) -> bool {
        assert!(percent <= 100);
        self.below(100) < percent
    }

    pub fn index(&mut self, count: usize) -> usize {
        assert!(count > 0);
        let limit = u64::try_from(count).expect("counts fit in u64");
        usize::try_from(self.below(limit)).expect("the index is below the count")
    }

    pub fn pick<'items, Item>(&mut self, items: &'items [Item]) -> &'items Item {
        &items[self.index(items.len())]
    }
}
