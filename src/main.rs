//! shypad binary entry point.
//!
//! The full CLI (daemon / new / toggle / list) is wired up alongside the GTK
//! application in a later step. For now this is a placeholder so the crate builds.

fn main() {
    println!("shypad {}", env!("CARGO_PKG_VERSION"));
}
