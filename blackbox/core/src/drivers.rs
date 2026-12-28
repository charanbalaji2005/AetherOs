//! Advice about drivers, based only on what the kernel reports.
use crate::hardware::Hardware;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Advice {
    pub device: String,
    pub status: String,
    pub ok: bool,
    /// BlackBox OS package that would help, if there is one.
    pub package: Option<String>,
}

pub fn advise(hw: &Hardware) -> Vec<Advice> {
    let mut out = Vec::new();
    for g in &hw.gpus {
        let device = format!("{} {}", g.vendor, g.name.as_deref().unwrap_or("graphics"));
        // NVIDIA's current driver starts with the Turing chips (GTX 16 and RTX 20).
        // Version 580 is the last for Maxwell, Pascal and Volta (GTX 750 to GTX 10).
        let nv = match g.device_id { 0x1e00.. => Some("nvidia-driver"), 0x1340..=0x1dff => Some("nvidia-driver-580"), _ => None };
        let (status, ok, package) = match (g.vendor_id, g.driver.as_deref()) {
            (0x10de, Some("nvidia")) => ("NVIDIA driver in use".to_string(), true, None),
            (0x10de, Some("nouveau")) if nv.is_none() => ("Open-source driver in use. NVIDIA no longer makes a driver for this older card.".into(), true, None),
            (0x10de, Some("nouveau")) => ("Open-source driver in use. NVIDIA's own driver is faster and needed for CUDA.".into(), true, nv.map(Into::into)),
            (0x10de, _) => ("No driver is active".into(), false, Some(nv.unwrap_or("linux-firmware-nvidia").into())),
            (_, Some(d)) => (format!("Working ({d})"), true, None),
            (_, None) => ("No driver is active".into(), false, Some("linux-firmware".into())),
        };
        out.push(Advice { device, status, ok, package });
    }
    for d in hw.undriven.iter().filter(|d| d.class >> 16 != 0x03) {
        let kind = match d.class >> 16 { 0x01 => "Storage controller", 0x02 => "Network adapter", _ => "Multimedia device" };
        out.push(Advice {
            device: d.name.clone().unwrap_or_else(|| format!("{kind} {:04x}:{:04x}", d.vendor_id, d.device_id)),
            status: format!("{kind} has no driver"), ok: false,
            package: matches!(d.class >> 16, 0x02 | 0x04).then(|| "linux-firmware".into()),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::*;
    #[test]
    fn advice() {
        let gpu = |v, d: Option<&str>| Gpu { vendor_id: v, device_id: 0x2684, driver: d.map(Into::into), ..Default::default() };
        let hw = Hardware { gpus: vec![gpu(0x8086, Some("i915")), gpu(0x10de, Some("nouveau")), gpu(0x1002, None)],
            undriven: vec![PciDevice { vendor_id: 0x14c3, device_id: 1, class: 0x028000, ..Default::default() }], ..Default::default() };
        let a = advise(&hw);
        assert_eq!(a.len(), 4);
        assert!(a[0].ok && a[0].package.is_none());
        assert_eq!(a[1].package.as_deref(), Some("nvidia-driver"));
        assert!(!a[2].ok);
        let old = Hardware { gpus: vec![Gpu { device_id: 0x1b80, ..gpu(0x10de, Some("nouveau")) }], ..Default::default() };
        assert_eq!(advise(&old)[0].package.as_deref(), Some("nvidia-driver-580"));
        let older = Hardware { gpus: vec![Gpu { device_id: 0x1180, ..gpu(0x10de, Some("nouveau")) }], ..Default::default() };
        assert_eq!(advise(&older)[0].package, None);
        assert_eq!(a[3].device, "Network adapter 14c3:0001");
    }
}
