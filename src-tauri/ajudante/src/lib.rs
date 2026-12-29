//! O que precisa de administrador, fora do app: destravar o receptor e trocar os
//! arquivos numa atualização. O app usa daqui a lista de arquivos e a busca no USB.
pub mod arquivos;
pub mod receptor;
pub mod servico;
pub mod troca;
pub mod usb;

pub(crate) fn utf16(t: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    t.as_ref().encode_wide().chain([0]).collect()
}

/// A pasta de instalação: onde está este executável.
pub fn pasta_do_programa() -> std::io::Result<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    exe.parent().map(Into::into).ok_or_else(|| std::io::ErrorKind::NotFound.into())
}
