//! Prints what discovery finds, which is how a human checks it against a disk.
fn main() {
    let mut args = std::env::args().skip(1);
    if let Some(directory) = args.next() {
        println!("{:#?}", rakata_install::examine_directory(&directory));
        return;
    }
    let found = rakata_install::discover();
    println!("{} installation(s)", found.len());
    for install in &found {
        println!(
            "  {:?}/{:?} modules={:<4} override={:<5} tp={:<5} root={}",
            install.game(),
            install.identified.marker,
            install.modules,
            install.override_entries,
            install.has_texture_packs,
            install.root.display()
        );
        if install.found_at != install.root {
            println!("      found at {}", install.found_at.display());
        }
    }
}
