//! The events of the CD player, which most of the tests are about.

pub struct Play;
pub struct EndPause;
pub struct Stop;
pub struct Pause;
pub struct OpenClose;
pub struct NextSong;
pub struct PreviousSong;

pub struct CdDetected {
    pub disk_type: DiskType,
}

#[derive(PartialEq)]
pub enum DiskType {
    Cd,
    Dvd,
}

pub const CD: CdDetected = CdDetected {
    disk_type: DiskType::Cd,
};
pub const DVD: CdDetected = CdDetected {
    disk_type: DiskType::Dvd,
};

/// To test a guard, only CDs are understood.
pub fn good_disk_format<C>(_context: &C, event: &CdDetected) -> bool {
    event.disk_type == DiskType::Cd
}
