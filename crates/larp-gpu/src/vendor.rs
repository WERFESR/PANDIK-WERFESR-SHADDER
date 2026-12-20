//! The host adapter's vendor, by its PCI vendor ID: as much of VODKA's `vendor.rs` as its
//! built-in DLSS 5 (`dlss::nr`) asks for.

pub(crate) const AMD: u32 = 0x1002;
pub(crate) const NVIDIA: u32 = 0x10de;
const INTEL: u32 = 0x8086;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Other(u32),
}

impl From<u32> for Vendor {
    fn from(id: u32) -> Self {
        match id {
            NVIDIA => Self::Nvidia,
            AMD => Self::Amd,
            INTEL => Self::Intel,
            other => Self::Other(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_by_pci_id() {
        assert_eq!(Vendor::from(0x10de), Vendor::Nvidia);
        assert_eq!(Vendor::from(0x1002), Vendor::Amd);
        assert_eq!(Vendor::from(0x8086), Vendor::Intel);
        assert_eq!(Vendor::from(0x1234), Vendor::Other(0x1234));
    }
}
