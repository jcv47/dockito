fn main() {
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        // Sin declarar que conoce Windows 10, no puede poner una ventana con capas dentro
        // de otra, que es como va el fondo en movimiento detrás de los iconos.
        let manifest = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
<supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
</application></compatibility>
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
<requestedExecutionLevel level="asInvoker" uiAccess="false"/>
</requestedPrivileges></security></trustInfo>
</assembly>"#;
        // Sus DLL salen solo de System32: una puesta a su lado, en Descargas, no se carga.
        if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
            println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        }
        winresource::WindowsResource::new().set("CompanyName", "Dockito").set("ProductName", "Dockito").set("FileDescription", "Dockito").set_manifest(manifest).set_icon("dockito.ico").compile().expect("incrustar el icono");
    }
}
