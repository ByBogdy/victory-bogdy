# Instalación y actualización

## Qué se puede instalar

Se incluyen la biblioteca de rendimiento y un runtime experimental de Windows que ya compila y supera la inspección/enlace del ejecutable local. **El arranque y la jugabilidad siguen sin verificar.** Las builds publicadas están en [Releases](https://github.com/ByBogdy/victory-bogdy/releases); consulta la [guía del runtime](BUILD_GUIDE.md). No se distribuye el juego. Compilar y ejecutar las pruebas unitarias no requiere sus archivos.

## Requisitos de Windows x64

- [Git oficial](https://git-scm.com/downloads/win).
- [Rust mediante rustup](https://rust-lang.org/tools/install/), versión fijada **1.98.1**.
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) con componentes C++ para escritorio/x64 y Windows SDK.
- [PowerShell 7](https://learn.microsoft.com/powershell/scripting/install/installing-powershell-on-windows) para los scripts.

No se exige una GPU concreta para las pruebas: los módulos todavía no envían trabajo a un backend gráfico. GitHub CLI solo hace falta para publicar como mantenedor.

## Descargar, probar y compilar

Abre PowerShell en una carpeta tuya:

```powershell
git clone https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
rustup toolchain install 1.98.1 --profile minimal --component rustfmt --component clippy
rustc --version
cargo test --workspace --locked
cargo build --workspace --release --locked
```

`rust-toolchain.toml` selecciona Rust y `Cargo.lock` fija la resolución de paquetes. La biblioteca actual no usa dependencias Rust externas. Se compila en `target/release/`; no es un ejecutable jugable. La suite actual contiene **cinco pruebas unitarias** con datos sintéticos. [Resultados comprobados](TEST_RESULTS.md).

Validación completa sobre una copia limpia y con los cambios confirmados:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/VALIDATE_SOURCE.ps1
```

Ese `RemoteSigned` afecta solo a ese proceso; no cambies la política global de Windows. Para validar trabajo revisado aún sin commit puede añadirse `-AllowDirty`; la publicación exige un commit limpio.

## Actualizar fuentes

```powershell
git status --short
git pull --ff-only
cargo test --workspace --locked
cargo build --workspace --release --locked
```

Conserva tu trabajo local antes de actualizar. Si Git indica un conflicto, examínalo; no borres archivos ni uses un reset para ocultarlo. Esta versión no modifica Windows, la instalación del juego, partidas o cachés.

## Publicación automática para mantenedores

Se necesita permiso de escritura en el destino y [GitHub CLI oficial](https://cli.github.com/):

```powershell
gh auth login --hostname github.com --git-protocol https --web --scopes workflow
gh auth setup-git --hostname github.com
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/ENABLE_AUTO_UPDATES.ps1
```

El hook local comprueba formato, pruebas, lint, sintaxis de PowerShell y archivos publicables, y sube el commit al origin configurado. El destino debe llamarse `victory-bogdy`. Si una comprobación o la red falla, el commit se conserva. GitHub Actions repite las pruebas de forma independiente.

Reintentar después de corregir un fallo:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/PUBLISH_UPDATE.ps1
```

Desactivar la subida automática en esta copia:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/ENABLE_AUTO_UPDATES.ps1 -Disable
```

Solo cambia la configuración Git de esta copia. No se instala un servicio de Windows, tarea programada, programa de inicio o actualizador de ejecutables. No se integra automáticamente código de las referencias. Pasar las pruebas de fuentes no convierte una versión en un port estable.

Las notificaciones usan el secreto de Actions `BOGDY_DISCORD_WEBHOOK`; su valor nunca se escribe en el código. Tras validar `main`, se envían dos mensajes separados, en español e inglés.

## Errores frecuentes

| Problema | Acción |
| --- | --- |
| Falta `git`, `rustup` o `cargo` | Termina la instalación oficial y abre otra terminal. |
| Falta `link.exe` o bibliotecas del SDK | Revisa C++ x64 y Windows SDK. |
| Falla el formato | Ejecuta `cargo fmt --all`, revisa y vuelve a validar. |
| Windows bloquea el script | Usa el comando por proceso indicado arriba; conserva las protecciones. |
| La publicación detecta cambios sin commit | Revisa y confirma solo las fuentes previstas. |
| GitHub rechaza un workflow | Añade el permiso `workflow` a la conexión de GitHub CLI. |
| El build del workspace solo genera una biblioteca | Usa `scripts/BUILD_AMD.ps1` para el runtime separado y consulta BUILD_GUIDE.md. La jugabilidad sigue sin verificar. |

Usa la plantilla de incidencias con texto saneado y el commit. No adjuntes archivos del juego, informes privados, credenciales o rutas personales.

**Discord: https://discord.gg/Q2qbVBvW9c**.
