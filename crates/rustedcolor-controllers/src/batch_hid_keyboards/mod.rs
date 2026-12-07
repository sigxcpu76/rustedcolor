pub mod anne_pro2;
pub mod cherry;
pub mod common;
pub mod cooler_master;
pub mod dark_project;
pub mod das;
pub mod ducky;
pub mod evision;
pub mod fnatic;
pub mod gaizonggai;
pub mod keyboard_layout;
pub mod keychron;
pub mod lenovo;
pub mod lenovo_devices;
pub mod mintaka;
pub mod mnt;
pub mod mountain;
pub mod mountain_layouts;
pub mod qmk;
pub mod qmk_keychron_patches;
pub mod red_square;
pub mod roccat;
pub mod roccat_layouts;
pub mod royuan;
pub mod sinowealth;
pub mod skyloong;
pub mod valkyrie;
pub mod winbond;
pub mod witmod;
pub mod xpg_summoner;
pub mod zet;

use rustedcolor_core::ResourceManager;

pub fn register_detectors(rm: &ResourceManager) {
    qmk::register_detectors(rm);
    cooler_master::register_detectors(rm);
    roccat::register_detectors(rm);
    lenovo::register_detectors(rm);
    sinowealth::register_detectors(rm);
    evision::register_detectors(rm);
    mountain::register_detectors(rm);
    royuan::register_detectors(rm);
    cherry::register_detectors(rm);
    keychron::register_detectors(rm);
    ducky::register_detectors(rm);
    das::register_detectors(rm);
    fnatic::register_detectors(rm);
    anne_pro2::register_detectors(rm);
    dark_project::register_detectors(rm);
    gaizonggai::register_detectors(rm);
    mintaka::register_detectors(rm);
    mnt::register_detectors(rm);
    red_square::register_detectors(rm);
    skyloong::register_detectors(rm);
    valkyrie::register_detectors(rm);
    winbond::register_detectors(rm);
    witmod::register_detectors(rm);
    xpg_summoner::register_detectors(rm);
    zet::register_detectors(rm);
}

#[cfg(test)]
mod tests;
