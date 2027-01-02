#![cfg_attr(not(test), windows_subsystem = "windows")]

#[macro_use]
#[cfg_attr(not(windows), allow(dead_code, unused_macros))]
mod lang;
#[cfg_attr(not(windows), allow(dead_code))]
mod agenda;
#[cfg_attr(not(windows), allow(dead_code))]
mod back;
#[cfg_attr(not(windows), allow(dead_code))]
mod beam;
#[cfg(windows)]
mod boost;
#[cfg_attr(not(windows), allow(dead_code))]
mod config;
#[cfg_attr(not(windows), allow(dead_code))]
mod style;
mod cut;
mod cursor;
#[cfg_attr(not(windows), allow(dead_code))]
mod icons;
#[cfg_attr(not(windows), allow(dead_code))]
mod isle;
#[cfg_attr(not(windows), allow(dead_code))]
mod health;
#[cfg_attr(not(windows), allow(dead_code))]
mod history;
#[cfg_attr(not(windows), allow(dead_code))]
mod load;
#[cfg_attr(not(windows), allow(dead_code))]
mod lyrics;
#[cfg_attr(not(windows), allow(dead_code))]
mod poster;
#[cfg_attr(not(windows), allow(dead_code))]
mod desk;
#[cfg_attr(not(windows), allow(dead_code))]
mod draw;
#[cfg(windows)]
mod dock;
#[cfg(windows)]
mod jobs;
#[cfg(windows)]
mod find;
#[cfg_attr(not(windows), allow(dead_code))]
mod emoji;
#[cfg(windows)]
mod film;
#[cfg(windows)]
mod glass;
#[cfg(windows)]
mod install;
#[cfg(windows)]
mod lean;
#[cfg(windows)]
mod ram;
#[cfg_attr(not(windows), allow(dead_code))]
mod link;
#[cfg_attr(not(windows), allow(dead_code))]
mod phone;
#[cfg(windows)]
mod live;
#[cfg(windows)]
mod reel;
#[cfg(windows)]
mod saver;
#[cfg(windows)]
mod media;
#[cfg_attr(not(windows), allow(dead_code))]
mod query;
#[cfg_attr(not(windows), allow(dead_code))]
mod units;
#[cfg_attr(not(windows), allow(dead_code))]
mod unpack;
mod fetch;
#[cfg(windows)]
mod pc;
#[cfg(windows)]
mod pdh;
#[cfg(windows)]
mod pods;
#[cfg(windows)]
mod quick;
#[cfg(windows)]
mod space;
#[cfg_attr(not(windows), allow(dead_code))]
mod specs;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod swift;
#[cfg(windows)]
mod theme;
#[cfg_attr(not(windows), allow(dead_code))]
mod tidy;
#[cfg_attr(not(windows), allow(dead_code))]
mod tile;
#[cfg_attr(not(windows), allow(dead_code))]
mod touch;
#[cfg(windows)]
mod tune;
#[cfg(windows)]
mod update;
#[cfg(windows)]
mod verse;
#[cfg_attr(not(windows), allow(dead_code))]
mod widget;
#[cfg_attr(not(windows), allow(dead_code))]
mod wifi;
#[cfg(windows)]
mod wlan;

fn main() {
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some(ram::ORDER) {
        return ram::scrub();
    }
    #[cfg(windows)]
    dock::run();
    #[cfg(not(windows))]
    eprintln!("Dockito solo funciona en Windows.");
}
