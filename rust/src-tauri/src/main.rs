#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    kgate_lib::cekirdek::dll_arama_sikilastir();
    kgate_lib::run();
}
