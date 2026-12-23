#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    TwoHeads,
    Filled,
    Rounded,
    SquareEnds,
    Round,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extras(u8);

impl Extras {
    pub const NONE: Extras = Extras(0);

    pub fn from_bits(bits: u8) -> Extras {
        Extras(bits & ALL_BITS)
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn has(self, extra: Extra) -> bool {
        self.0 & bit(extra) != 0
    }

    pub fn toggled(self, extra: Extra) -> Extras {
        Extras(self.0 ^ bit(extra))
    }
}

pub const EXTRAS: [Extra; 5] = [Extra::TwoHeads, Extra::Filled, Extra::Rounded, Extra::SquareEnds, Extra::Round];

const ALL_BITS: u8 = (1 << EXTRAS.len()) - 1;

fn bit(extra: Extra) -> u8 {
    1 << extra as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_an_extra_twice_takes_it_off_again() {
        let two_heads = Extras::default().toggled(Extra::TwoHeads);

        assert!(two_heads.has(Extra::TwoHeads));
        assert!(!two_heads.toggled(Extra::TwoHeads).has(Extra::TwoHeads));
    }

    #[test]
    fn bits_from_a_later_version_are_dropped() {
        assert_eq!(Extras::from_bits(0xFF), Extras::from_bits(ALL_BITS));
        assert_eq!(Extras::from_bits(Extras::default().toggled(Extra::TwoHeads).bits()).bits(), 1);
    }
}
