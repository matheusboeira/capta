const MAKERS: [(u32, &str); 3] = [(0x10DE, "NVIDIA"), (0x8086, "Intel"), (0x1002, "AMD")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicsCard {
    pub maker: Option<&'static str>,
    pub records_av1: bool,
}

pub fn maker_of(vendor: u32) -> Option<&'static str> {
    MAKERS.iter().find(|(number, _)| *number == vendor).map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_called_by_its_maker_when_it_is_a_known_one() {
        assert_eq!([0x10DE, 0x8086, 0x1002, 0x1414].map(maker_of), [Some("NVIDIA"), Some("Intel"), Some("AMD"), None]);
    }
}
