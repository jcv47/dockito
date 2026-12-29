//! Idioma de la app. Cada texto va escrito en los dos, uno al lado del otro.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static EN: AtomicBool = AtomicBool::new(false);

pub fn set(en: bool) {
    EN.store(en, Relaxed);
}

/// Si la app se está mostrando en inglés.
pub fn en() -> bool {
    EN.load(Relaxed)
}

pub fn tr(es: &'static str, en: &'static str) -> &'static str {
    if self::en() { en } else { es }
}

/// "1.5" se escribe "1,5" en español.
pub fn decimals(s: String) -> String {
    if en() { s } else { s.replace('.', ",") }
}

/// `format!` con el texto en los dos idiomas.
macro_rules! say {
    ($es:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::lang::en() { format!($en $(, $a)*) } else { format!($es $(, $a)*) }
    };
}
