# M0 spike: what works on this machine

Measured on 2026-12-07.

## Machine

- `Win32_ComputerSystem`: **Dell Inc., Latitude 3400** (the brief says Latitude 3500; the machine reports 3400, a close sibling with the same BIOS family).
- Windows 11 Pro, build 26300, x64, 8 logical processors.
- fettle runs as a normal user. No admin was used for anything below except where noted.

## Battery

| Source | Normal user | Result |
| --- | --- | --- |
| `GetSystemPowerStatus` | yes | percent, AC state, charging flag |
| `IOCTL_BATTERY_QUERY_INFORMATION` (battery class driver) | yes | design 25080 mWh, full charge 25080 mWh, cycle count 0, maker "BYD", device "DELL 1VX1H11" |
| `IOCTL_BATTERY_QUERY_STATUS` | yes | remaining mWh, voltage, rate (0 while on AC and full enough) |
| `root\wmi` `BatteryStaticData` | no | "Generic failure" without admin |
| `root\wmi` `BatteryFullChargedCapacity`, `BatteryCycleCount`, `BatteryStatus` | yes | same values as the IOCTL path |

Decision: the IOCTL path is the primary source because it needs no admin. WMI only fills gaps.

Findings worth knowing:

- **Cycle count is 0.** Windows' own `powercfg /batteryreport` also says 0. fettle shows "Cycles not reported" instead of 0.
- **Design capacity moved.** The battery report history shows design capacity 34200 mWh until autumn 2025 and 25080 mWh now, with full charge also 25080. So the firmware now reports design equal to full charge, which makes "health" read 100%. fettle shows what the firmware says. In M2 the daily history keeps the first design capacity it ever saw, so a later drop like this can be shown as "design value changed by firmware" instead of a silent 100%.

## Charge limit (Dell)

| Path | Result |
| --- | --- |
| `root\dcim\sysman` namespace | **present**, with `biosattributes` and `wmisecurity` sub namespaces |
| `root\dcim\sysman\biosattributes` classes (`EnumerationAttribute`, `IntegerAttribute`, `BIOSAttributeInterface`) | present, but **Access denied** for a normal user |
| `root\dcim\sysman\wmisecurity` `PasswordObject` | Access denied for a normal user |
| Dell Command Configure `cctk.exe` | **not installed** |

Conclusion: the BIOS WMI path exists on this laptop and needs the elevated helper, as planned. The card shows "Dell BIOS" and "Set up helper".

Still to verify on the real machine (needs one elevated run, see below):

1. Whether `PrimaryBattChargeCfg` is listed and what its current value and possible values are.
2. Whether custom ranges are start 50 to 95 and stop 55 to 100 (the code validates these ranges in `battery/limit/dell.rs`).
3. Whether a BIOS admin password is set, which would block writes.

To get those answers, run once from an elevated terminal:

```
target\debug\fettle-helper.exe --probe-dell
```

It only reads. The output goes into this file and the Dell provider gets finalised in M2.

## Drives

| Source | Normal user | Result |
| --- | --- | --- |
| `GetLogicalDrives`, `GetDiskFreeSpaceExW`, `GetVolumeInformationW` | yes | C: 118 GiB NTFS, D: 238 GiB NTFS |
| `IOCTL_STORAGE_GET_DEVICE_NUMBER` on `\\.\C:` | yes | C: is disk 1, D: is disk 0 |
| `MSFT_PhysicalDisk` | yes | SAMSUNG MZ7TD256HAFV (SATA SSD), HFS128G39TND-N210A (SATA SSD), both "Healthy" |
| `MSFT_StorageReliabilityCounter` | **no data** for a normal user | empty result, not an error |

Conclusion: drive status without the helper relies on Windows' own health verdict. Temperature, wear, power-on hours and SMART need the helper (M4).

## Memory

See `docs/perf.md`.

## How to reproduce

```
cargo build -p fettle
target\debug\fettle.exe --spike
```

prints one JSON report of everything above.
