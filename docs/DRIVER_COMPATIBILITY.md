# Micrófono virtual

## En uso: VB-CABLE, sin repartirlo
La app lo descarga del sitio oficial a petición del usuario. Condiciones de su licencia: `PUBLISHING.md`.

## VirtualDrivers/Virtual-Audio-Driver 25.7.14: descartado
Paquete inspeccionado sin instalar (SHA-256 `dd105609…7292bd`).

| Comprobación | Resultado |
|---|---|
| Licencia | MIT |
| Transporte de audio al micro | **No.** `WriteBytes` rellena la captura con ceros: siempre silencio (código del repositorio; issue 18) |
| Firma | SignPath Foundation, no Microsoft. Hay informes de código 52 (issue 13) |
| Windows 10 | El INF exige la compilación 22000 (Windows 11) |
| Nombre VoiceGG | Cambiar el INF invalida el catálogo firmado |

## Requisitos de un driver propio
Según Microsoft, la firma por atestación exige un certificado EV y Partner Center:
https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-reqs

## Vías abiertas
- Encargar o licenciar un driver ya firmado y con marca propia (por ejemplo, Thesycon TVirtAudio,
  o el autor de VirtualDrivers, que ofrece versiones a medida). Precio y condiciones sin consultar.
- Certificado EV propio y driver basado en el ejemplo SysVAD de Microsoft.
- APO sobre el micro real: evita el micro virtual, pero sin firma parece exigir
  `DisableProtectedAudioDG`, prohibido por los requisitos.
