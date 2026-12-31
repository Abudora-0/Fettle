//! Raw disk access for SMART and the read test. Opening \\.\PhysicalDriveN needs admin rights.
//! The helper only returns SMART bytes and read timings, never disk contents.

use std::ffi::c_void;
use std::mem::{offset_of, size_of};
use std::time::Instant;

use fettle_proto::{to_hex, HelperError, ReadSample, SmartRaw, MAX_SAMPLE, SAMPLE_ALIGN};
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    BusTypeNvme, BusTypeUsb, CreateFileW, ReadFile, SetFilePointerEx, FILE_BEGIN, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_FLAG_NO_BUFFERING, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, STORAGE_BUS_TYPE,
};
use windows::Win32::Storage::IscsiDisc::{
    ATA_FLAGS_DATA_IN, ATA_FLAGS_DRDY_REQUIRED, ATA_PASS_THROUGH_EX, IOCTL_ATA_PASS_THROUGH,
    IOCTL_SCSI_PASS_THROUGH_DIRECT, SCSI_IOCTL_DATA_IN, SCSI_PASS_THROUGH_DIRECT,
};
use windows::Win32::System::Ioctl::{
    NVMeDataTypeLogPage, PropertyStandardQuery, ProtocolTypeNvme, StorageDeviceProperty,
    StorageDeviceProtocolSpecificProperty, GET_LENGTH_INFORMATION, IOCTL_DISK_GET_LENGTH_INFO,
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_ID, STORAGE_PROTOCOL_SPECIFIC_DATA,
    STORAGE_QUERY_TYPE,
};
use windows::Win32::System::IO::DeviceIoControl;

const NVME_LOG_HEALTH: u32 = 2;
const SMART_READ_DATA: u8 = 0xd0;
const SMART_READ_THRESHOLDS: u8 = 0xd1;
const SMART_RETURN_STATUS: u8 = 0xda;

fn failed(message: String) -> HelperError {
    HelperError::Failed { message }
}

fn not_supported() -> HelperError {
    HelperError::NotSupported { reason: "this drive does not pass SMART data through".into() }
}

struct Disk(HANDLE);

impl Drop for Disk {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

impl Disk {
    fn open(n: u32, access: u32, flags: FILE_FLAGS_AND_ATTRIBUTES) -> Result<Disk, HelperError> {
        let path = HSTRING::from(format!(r"\\.\PhysicalDrive{n}"));
        unsafe { CreateFileW(&path, access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, flags, None) }
            .map(Disk)
            .map_err(|e| failed(format!("cannot open disk {n}: {}", e.message())))
    }

    /// One DeviceIoControl call with the same buffer for input and output.
    fn ioctl<T>(&self, code: u32, buf: &mut T) -> windows::core::Result<()> {
        let p = buf as *mut T as *mut c_void;
        let size = size_of::<T>() as u32;
        let mut returned = 0u32;
        unsafe { DeviceIoControl(self.0, code, Some(p), size, Some(p), size, Some(&mut returned), None) }
    }

    fn bus(&self) -> Option<STORAGE_BUS_TYPE> {
        #[repr(C)]
        union Buf {
            query: (STORAGE_PROPERTY_ID, STORAGE_QUERY_TYPE, u32),
            desc: STORAGE_DEVICE_DESCRIPTOR,
            _room: [u64; 128],
        }
        let mut buf = Buf { _room: [0; 128] };
        buf.query = (StorageDeviceProperty, PropertyStandardQuery, 0);
        self.ioctl(IOCTL_STORAGE_QUERY_PROPERTY, &mut buf).ok()?;
        Some(unsafe { buf.desc.BusType })
    }

    fn len(&self) -> Option<u64> {
        let mut info = GET_LENGTH_INFORMATION::default();
        self.ioctl(IOCTL_DISK_GET_LENGTH_INFO, &mut info).ok()?;
        u64::try_from(info.Length).ok()
    }
}

pub fn smart(n: u32) -> Result<SmartRaw, HelperError> {
    let disk = Disk::open(n, (GENERIC_READ | GENERIC_WRITE).0, FILE_FLAGS_AND_ATTRIBUTES(0))?;
    let bus = disk.bus();
    if bus == Some(BusTypeNvme) {
        nvme(&disk)
    } else if bus == Some(BusTypeUsb) {
        // USB boxes speak SCSI. Most that pass health data on want the ATA command wrapped in it.
        ata(&disk).or_else(|_| sat(&disk)).map_err(|_| not_supported())
    } else {
        ata(&disk)
    }
}

#[repr(C)]
struct AtaBuf {
    pt: ATA_PASS_THROUGH_EX,
    data: [u8; 512],
}

/// Runs one SMART subcommand. Returns the task file the drive answered with and the data sector.
fn ata_command(disk: &Disk, feature: u8) -> Result<([u8; 8], [u8; 512]), HelperError> {
    let with_data = feature != SMART_RETURN_STATUS;
    let mut buf = AtaBuf { pt: ATA_PASS_THROUGH_EX::default(), data: [0; 512] };
    buf.pt.Length = size_of::<ATA_PASS_THROUGH_EX>() as u16;
    buf.pt.AtaFlags = (ATA_FLAGS_DRDY_REQUIRED | if with_data { ATA_FLAGS_DATA_IN } else { 0 }) as u16;
    buf.pt.DataTransferLength = if with_data { 512 } else { 0 };
    buf.pt.TimeOutValue = 5;
    buf.pt.DataBufferOffset = offset_of!(AtaBuf, data);
    // Features, sector count, LBA low, LBA mid, LBA high, device, command (SMART), reserved.
    buf.pt.CurrentTaskFile = [feature, 1, 1, 0x4f, 0xc2, 0xa0, 0xb0, 0];
    disk.ioctl(IOCTL_ATA_PASS_THROUGH, &mut buf)
        .map_err(|e| failed(format!("SMART command failed: {}", e.message())))?;
    // On return byte 6 is the status register; bit 0 means the drive rejected the command.
    if buf.pt.CurrentTaskFile[6] & 1 != 0 {
        return Err(failed("the drive rejected the SMART command".into()));
    }
    Ok((buf.pt.CurrentTaskFile, buf.data))
}

fn ata(disk: &Disk) -> Result<SmartRaw, HelperError> {
    let (_, data) = ata_command(disk, SMART_READ_DATA)?;
    let thresholds = ata_command(disk, SMART_READ_THRESHOLDS).ok().map(|(_, t)| to_hex(&t));
    let passed = ata_command(disk, SMART_RETURN_STATUS).ok().and_then(|(tf, _)| match (tf[3], tf[4]) {
        (0x4f, 0xc2) => Some(true),
        (0xf4, 0x2c) => Some(false),
        _ => None,
    });
    Ok(SmartRaw::Ata { passed, data: to_hex(&data), thresholds })
}

#[repr(C)]
struct SatBuf {
    pt: SCSI_PASS_THROUGH_DIRECT,
    sense: [u8; 32],
}

/// The 16 byte ATA PASS-THROUGH command of the SCSI to ATA translation standard, for one SMART
/// subcommand that reads a sector.
fn sat_cdb(feature: u8) -> [u8; 16] {
    let mut cdb = [0u8; 16];
    cdb[0] = 0x85;
    cdb[1] = 4 << 1; // PIO data in
    cdb[2] = 0x0e; // from the drive, length is the sector count, in blocks
    cdb[4] = feature;
    cdb[6] = 1; // one sector
    cdb[8] = 1;
    cdb[10] = 0x4f;
    cdb[12] = 0xc2;
    cdb[13] = 0xa0;
    cdb[14] = 0xb0; // SMART
    cdb
}

fn sat_read(disk: &Disk, feature: u8) -> Result<[u8; 512], HelperError> {
    let mut data = Block([0; 4096]);
    let mut buf = SatBuf { pt: SCSI_PASS_THROUGH_DIRECT::default(), sense: [0; 32] };
    buf.pt.Length = size_of::<SCSI_PASS_THROUGH_DIRECT>() as u16;
    buf.pt.CdbLength = 16;
    buf.pt.SenseInfoLength = buf.sense.len() as u8;
    buf.pt.SenseInfoOffset = offset_of!(SatBuf, sense) as u32;
    buf.pt.DataIn = SCSI_IOCTL_DATA_IN as u8;
    buf.pt.DataTransferLength = 512;
    buf.pt.TimeOutValue = 5;
    buf.pt.DataBuffer = data.0.as_mut_ptr().cast();
    buf.pt.Cdb = sat_cdb(feature);
    disk.ioctl(IOCTL_SCSI_PASS_THROUGH_DIRECT, &mut buf)
        .map_err(|e| failed(format!("SMART command failed: {}", e.message())))?;
    let sector: [u8; 512] = data.0[..512].try_into().unwrap_or([0; 512]);
    // A box that ignores the command answers with nothing at all.
    if buf.pt.ScsiStatus != 0 || sector.iter().all(|&b| b == 0) {
        return Err(failed("the drive rejected the SMART command".into()));
    }
    Ok(sector)
}

fn sat(disk: &Disk) -> Result<SmartRaw, HelperError> {
    let data = sat_read(disk, SMART_READ_DATA)?;
    let thresholds = sat_read(disk, SMART_READ_THRESHOLDS).ok().map(|t| to_hex(&t));
    // The overall pass or fail answer lives in the status registers, which many boxes drop.
    Ok(SmartRaw::Ata { passed: None, data: to_hex(&data), thresholds })
}

fn nvme(disk: &Disk) -> Result<SmartRaw, HelperError> {
    // STORAGE_PROPERTY_QUERY with STORAGE_PROTOCOL_SPECIFIC_DATA as its AdditionalParameters.
    // The answer comes back in the same layout (STORAGE_PROTOCOL_DATA_DESCRIPTOR).
    #[repr(C)]
    struct Query {
        property: STORAGE_PROPERTY_ID,
        query: STORAGE_QUERY_TYPE,
        spec: STORAGE_PROTOCOL_SPECIFIC_DATA,
        data: [u8; 512],
    }
    let mut q = Query {
        property: StorageDeviceProtocolSpecificProperty,
        query: PropertyStandardQuery,
        spec: STORAGE_PROTOCOL_SPECIFIC_DATA {
            ProtocolType: ProtocolTypeNvme,
            DataType: NVMeDataTypeLogPage.0 as u32,
            ProtocolDataRequestValue: NVME_LOG_HEALTH,
            ProtocolDataOffset: size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32,
            ProtocolDataLength: 512,
            ..Default::default()
        },
        data: [0; 512],
    };
    disk.ioctl(IOCTL_STORAGE_QUERY_PROPERTY, &mut q)
        .map_err(|e| failed(format!("NVMe health log failed: {}", e.message())))?;
    let start = offset_of!(Query, spec) + q.spec.ProtocolDataOffset as usize;
    let bytes = unsafe { std::slice::from_raw_parts(&q as *const Query as *const u8, size_of::<Query>()) };
    let log = bytes.get(start..start + 512).ok_or_else(|| failed("NVMe health log came back short".into()))?;
    Ok(SmartRaw::Nvme { log: to_hex(log) })
}

#[derive(Clone, Copy)]
#[repr(C, align(4096))]
struct Block([u8; 4096]);

/// Times one unbuffered read. A failed read is a result, not an error: that is what the test looks for.
pub fn sample(n: u32, offset: u64, len: u32) -> Result<ReadSample, HelperError> {
    if len == 0 || len > MAX_SAMPLE || !offset.is_multiple_of(SAMPLE_ALIGN) || !u64::from(len).is_multiple_of(SAMPLE_ALIGN) {
        return Err(HelperError::BadRequest { message: "sample must be aligned and at most 8 MiB".into() });
    }
    let disk = Disk::open(n, GENERIC_READ.0, FILE_FLAG_NO_BUFFERING)?;
    let size = disk.len().ok_or_else(|| failed("cannot read the disk size".into()))?;
    if offset.checked_add(u64::from(len)).is_none_or(|end| end > size) {
        return Err(HelperError::OutOfRange { message: "sample is past the end of the disk".into() });
    }

    let mut blocks = vec![Block([0; 4096]); len as usize / 4096];
    let buf = unsafe { std::slice::from_raw_parts_mut(blocks.as_mut_ptr() as *mut u8, len as usize) };
    unsafe { SetFilePointerEx(disk.0, offset as i64, None, FILE_BEGIN) }
        .map_err(|e| failed(format!("seek failed: {}", e.message())))?;

    let start = Instant::now();
    let mut read = 0u32;
    let result = unsafe { ReadFile(disk.0, Some(buf), Some(&mut read), None) };
    let micros = start.elapsed().as_micros() as u64;
    let error = match result {
        Err(e) => Some((e.code().0 & 0xffff) as u32),
        Ok(()) if read != len => Some(38), // ERROR_HANDLE_EOF
        Ok(()) => None,
    };
    Ok(ReadSample { micros, error })
}

/// `fettle-helper --probe-smart`: prints what each disk returns, for checking by hand.
pub fn probe() {
    for n in 0..16 {
        let Ok(disk) = Disk::open(n, 0, FILE_FLAGS_AND_ATTRIBUTES(0)) else { continue };
        let bus = disk.bus().map(|b| b.0);
        drop(disk);
        let result = smart(n);
        println!("{}", serde_json::json!({ "disk": n, "bus": bus, "smart": result }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_match_the_sdk() {
        // DataBufferOffset must point right after the pass through header.
        assert_eq!(offset_of!(AtaBuf, data), size_of::<ATA_PASS_THROUGH_EX>());
        assert_eq!(size_of::<ATA_PASS_THROUGH_EX>(), 48);
        assert_eq!(size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>(), 40);
    }

    #[test]
    fn sat_wraps_the_smart_read() {
        let c = sat_cdb(SMART_READ_DATA);
        assert_eq!((c[0], c[4], c[6], c[10], c[12], c[14]), (0x85, 0xd0, 1, 0x4f, 0xc2, 0xb0));
        assert_eq!(size_of::<SCSI_PASS_THROUGH_DIRECT>(), 56);
    }

    #[test]
    fn bad_samples_are_refused_before_touching_a_disk() {
        assert!(matches!(sample(0, 1, 4096), Err(HelperError::BadRequest { .. })));
        assert!(matches!(sample(0, 0, 100), Err(HelperError::BadRequest { .. })));
        assert!(matches!(sample(0, 0, MAX_SAMPLE + 4096), Err(HelperError::BadRequest { .. })));
    }
}
