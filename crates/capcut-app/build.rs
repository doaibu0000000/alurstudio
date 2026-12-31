#[cfg(windows)]
const APP_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{e2011457-1546-43c5-a5fe-008deee3d3f0}"/>
      <supportedOS Id="{35138b9a-5d96-4fbd-8e2d-a2440225f93a}"/>
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <asmv3:application>
    <asmv3:windowsSettings xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">
      <longPathAware>true</longPathAware>
    </asmv3:windowsSettings>
  </asmv3:application>
</assembly>
"#;

#[cfg(windows)]
fn main() {
    use std::path::{Path, PathBuf};

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.ico");

    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }

    let ico = Path::new("assets/app.ico");
    if !ico.exists() {
        println!("cargo:warning=assets/app.ico tidak ditemukan — exe dibangun tanpa ikon tertanam");
        return;
    }

    let mut toolkit_dir: Option<PathBuf> = None;
    if let Ok(home) = std::env::var("USERPROFILE") {
        let mingw_bin = Path::new(&home).join(".zr-tools").join("mingw64").join("bin");
        if mingw_bin.join("windres.exe").exists() {
            toolkit_dir = Some(mingw_bin);
        }
    }

    if let Some(ref bin_dir) = toolkit_dir {
        let cur_path = std::env::var("PATH").unwrap_or_default();
        // SAFETY: build script runs single-threaded before spawning compiler tools.
        unsafe {
            std::env::set_var("PATH", format!("{};{}", bin_dir.display(), cur_path));
            std::env::set_var("WINDRES", bin_dir.join("windres.exe"));
        }
    }

    let is_gnu = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let gnu_manifest_installed =
        is_gnu && install_gnu_default_manifest_override(toolkit_dir.as_deref());

    let ico_str = ico.to_string_lossy().replace('\\', "/");
    let mut res = winresource::WindowsResource::new();
    res.set_icon(&ico_str);
    if !gnu_manifest_installed {
        res.set_manifest(APP_MANIFEST);
    }
    res.set("FileDescription", "AlurStudio");
    res.set("ProductName", "AlurStudio");
    res.set("OriginalFilename", "alurstudio.exe");
    if let Some(ref bin_dir) = toolkit_dir {
        res.set_toolkit_path(&bin_dir.to_string_lossy());
    }

    if let Err(err) = res.compile() {
        println!("cargo:warning=winresource gagal ({err}) — mencoba windres manual");
        embed_with_windres(&ico_str, toolkit_dir.as_deref(), !gnu_manifest_installed);
    }
}

/// On `windows-gnu` (MinGW-w64), GCC's `*endfile` spec links `default-manifest.o%s` automatically.
/// Compiling our ComCtl32 v6 + Win10/11 compatibility manifest as `OUT_DIR/default-manifest.o` and
/// adding `-B<OUT_DIR>/` cleanly overrides MinGW's stock manifest with zero duplicate `.rsrc` merge
/// warnings.
#[cfg(windows)]
fn install_gnu_default_manifest_override(toolkit: Option<&std::path::Path>) -> bool {
    use std::path::PathBuf;

    let windres = toolkit
        .map(|p| p.join("windres.exe"))
        .filter(|p| p.exists())
        .or_else(|| std::env::var_os("WINDRES").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("windres.exe"));

    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return false;
    };
    let out = PathBuf::from(out_dir);
    let manifest_path = out.join("alurstudio.manifest");
    let rc_path = out.join("alurstudio-manifest.rc");
    let obj_path = out.join("default-manifest.o");

    if std::fs::write(&manifest_path, APP_MANIFEST).is_err() {
        return false;
    }
    let manifest_str = manifest_path.to_string_lossy().replace('\\', "/");
    let rc_content = format!("1 24 \"{manifest_str}\"\n");
    if std::fs::write(&rc_path, rc_content).is_err() {
        return false;
    }

    let status = std::process::Command::new(&windres)
        .args(["-O", "coff", "-o"])
        .arg(&obj_path)
        .arg(&rc_path)
        .status();

    if matches!(status, Ok(s) if s.success()) && obj_path.exists() {
        let mut dir_arg = out.to_string_lossy().replace('\\', "/");
        if !dir_arg.ends_with('/') {
            dir_arg.push('/');
        }
        println!("cargo:rustc-link-arg=-B{dir_arg}");
        true
    } else {
        false
    }
}

#[cfg(windows)]
fn embed_with_windres(ico_path: &str, toolkit: Option<&std::path::Path>, include_manifest: bool) {
    use std::path::PathBuf;

    let windres = toolkit
        .map(|p| p.join("windres.exe"))
        .filter(|p| p.exists())
        .or_else(|| std::env::var_os("WINDRES").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("windres.exe"));

    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };
    let out = PathBuf::from(out_dir);
    let rc_path = out.join("alurstudio-icon.rc");
    let obj_path = out.join("alurstudio-icon.o");

    let manifest_line = if include_manifest {
        let manifest_path = out.join("alurstudio.manifest");
        if std::fs::write(&manifest_path, APP_MANIFEST).is_err() {
            return;
        }
        let manifest_str = manifest_path.to_string_lossy().replace('\\', "/");
        format!("1 24 \"{manifest_str}\"\n")
    } else {
        String::new()
    };

    let rc_content = format!(
        concat!(
            "1 ICON \"{icon}\"\n",
            "{manifest_line}",
            "1 VERSIONINFO\n",
            "FILEVERSION 0,2,0,0\n",
            "PRODUCTVERSION 0,2,0,0\n",
            "BEGIN\n",
            "  BLOCK \"StringFileInfo\"\n",
            "  BEGIN\n",
            "    BLOCK \"040904B0\"\n",
            "    BEGIN\n",
            "      VALUE \"FileDescription\", \"AlurStudio\"\n",
            "      VALUE \"ProductName\", \"AlurStudio\"\n",
            "      VALUE \"OriginalFilename\", \"alurstudio.exe\"\n",
            "      VALUE \"FileVersion\", \"0.2.0\"\n",
            "      VALUE \"ProductVersion\", \"0.2.0\"\n",
            "    END\n",
            "  END\n",
            "  BLOCK \"VarFileInfo\"\n",
            "  BEGIN\n",
            "    VALUE \"Translation\", 0x409, 1200\n",
            "  END\n",
            "END\n",
        ),
        icon = ico_path,
        manifest_line = manifest_line
    );

    if std::fs::write(&rc_path, rc_content).is_err() {
        return;
    }

    let status = std::process::Command::new(&windres)
        .args(["-O", "coff", "-o"])
        .arg(&obj_path)
        .arg(&rc_path)
        .status();

    if matches!(status, Ok(s) if s.success()) {
        println!("cargo:rustc-link-arg-bins={}", obj_path.display());
    }
}

#[cfg(not(windows))]
fn main() {}
