fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(err) = res.compile() {
            eprintln!("Error al compilar el recurso de ícono para Windows: {err}");
            std::process::exit(1);
        }
    }
}