# VIctory Bogdy V1 (1.0.0) — AMD, primera versión estable

GRAND THEFT AUTO 6 - BY BOGDY. Una capa de compatibilidad que ejecuta la
versión de Xbox Series del juego de forma nativa en Windows, a partir de
archivos que aportas tú. Ajustada para AMD Radeon y Ryzen.

**Este repositorio no contiene archivos, código ni recursos del juego.**
Necesitas tu propia copia. No está afiliado ni respaldado por el
desarrollador ni el editor del juego.

English: [README.md](README.md). Créditos y licencias:
[NOTICE.md](NOTICE.md).

## Qué es la V1

La V1, la primera versión estable (desarrollada como beta23), tiene una nueva base de motor (ver NOTICE.md) con la capa de
VIctory Bogdy encima:

- Título e icono de la ventana, menú F1 con los colores de VIctory Bogdy.
- Modos de imagen en un clic (Series S + AMD FSR, Series S, Series X a
  1080p o 1440p nativo), versión de FSR, modo de pantalla, anisotropía 16x.
- Botones del mando reasignables (mandos de Xbox y PlayStation; los de
  PlayStation usan el `SDL3.dll` incluido), sensibilidad e inversión del
  ratón.
- AMD: sin pérdida de la gráfica en la cinemática inicial en RX 9060/9070
  (RDNA 4), sin el cuelgue de samplers en Radeon, Anti-Lag 2 opcional.
- Pipelines: los ~1.000 programas grandes de ray tracing ya no bloquean el
  inicio; `PREPARE_AMD.ps1` compila todos los pipelines antes de jugar.
- Traído de las betas 9-22 de VIctory Bogdy: el juego ve como mucho 2 GiB
  de su propia memoria (texturas más nítidas), los ajustes de imagen de la
  beta22, descompresión BCPack más rápida, audio decodificado fuera de los
  hilos del juego.
- Opcional: saltar los vídeos de la intro (ajuste del launcher, apagado por
  defecto).

## Jugar

Usa el launcher de VIctory Bogdy (0.4.0 o posterior), o ejecuta
`scripts\PLAY_AMD.ps1` del paquete. Tus datos y cachés están en
`%LOCALAPPDATA%\VIctoryBogdy`.

## Interruptores

Cada cambio de arriba se puede apagar con una variable de entorno
(`VICTORY_*`, o `BOGDY_*` para las opciones del motor; los nombres del motor
original también se aceptan). Ver
[docs/environment-variables.md](docs/environment-variables.md).

## Compilar

```powershell
scripts\BUILD_AMD.ps1 -CpuTarget znver2   # o generic
```

## Licencia

GPL-3.0 o posterior. Ver [LICENSE](LICENSE) y [NOTICE.md](NOTICE.md).
