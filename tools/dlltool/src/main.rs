// Minimal dlltool shim for x86_64-pc-windows-gnu when building windows >= 0.61 (used by rf-glass).
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |flag: &str| {
        args.iter()
            .position(|x| x == flag)
            .and_then(|i| args.get(i + 1))
            .unwrap_or_else(|| panic!("missing {flag}"))
            .clone()
    };
    let mut def = std::fs::read_to_string(get("-d")).unwrap();
    if !def.starts_with("LIBRARY") {
        def = format!("LIBRARY {}\n{def}", get("-D"));
    }
    let lib =
        implib::ImportLibrary::new(&def, implib::MachineType::AMD64, implib::Flavor::Gnu).unwrap();
    lib.write_to(&mut std::fs::File::create(get("-l")).unwrap())
        .unwrap();
}
