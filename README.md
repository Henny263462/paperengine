<img src="assets/icon.svg" width="64" height="64" alt="">

# PaperEngine

Live-Wallpaper-Engine für Windows 10/11, komplett in Rust: Renderer, Sicherheits-Scanner und Oberfläche ([rust-glass](https://github.com/MasterKPG/rust-glass)).
Echtes Liquid Glass mit Lichtbrechung, Dispersion und Glanzkante über dem gewählten Wallpaper, oder Matt Weiß/Schwarz.

## Installieren

Den Installer `PaperEngine-Setup.exe` gibt es unter [Releases](../../releases/latest). Er installiert pro Benutzer, ohne Administratorrechte.

## Bauen und starten

```powershell
cargo build --release
.\target\release\paperengine.exe          # Oberfläche (startet die Engine automatisch)
.\target\release\paperengine-engine.exe   # nur die Engine (Tray-Icon)
.\scripts\build-installer.ps1              # Installer nach dist\PaperEngine-Setup.exe
```

Voraussetzungen: Rust ≥ 1.95, Windows 10/11 mit WebView2-Runtime (bei Windows 11 vorinstalliert), DirectX 12.

## Aufbau

| Crate | Binary | Aufgabe |
|---|---|---|
| `crates/core` | – | Datenmodell, Konfiguration, Bibliothek (lokal, Steam Workshop, Lively, Ordner), Steam-Erkennung, Sicherheits-Scanner, Import |
| `crates/engine` | `paperengine-engine.exe` | Fenster hinter den Desktop-Icons, wgpu-Renderer, WebView2-Host, Audio-Analyse, Auto-Pause, Tray |
| `crates/app` | `paperengine.exe` | Oberfläche (rust-glass, wgpu) |

Für Screenshots ohne Fenster: `paperengine.exe --shots <ordner>` rendert alle Seiten unsichtbar (Umgebungsvariablen `PE_SHOT_THEMES=all`, `PE_SHOT_PAGES=0,1, PE_SHOT_TAB=3, PE_SHOT_CLICK=x,y`, `PE_SHOT_SELECT=<id>`).

UI und Engine sind getrennte Prozesse. Ein Absturz der Oberfläche lässt das Wallpaper weiterlaufen, und die UI kann ohne laufendes Wallpaper geschlossen werden.
Sie kommunizieren über Dateien in `%APPDATA%\PaperEngine`: `config.json` (UI → Engine), `status.json` (Engine → UI, Heartbeat), `scan_cache.json` und `quit.flag`.

## Wallpaper-Typen

| Typ | Renderer | Hinweise |
|---|---|---|
| Bild (png, jpg, webp, bmp) | wgpu, nativ | rendert nur bei Änderungen, 0 % Last im Ruhezustand |
| Shader (WGSL) | wgpu, nativ | Uniforms: Auflösung, Zeit, Maus, Audio-Spektrum (64 Bänder), Pegel |
| Shadertoy (GLSL `mainImage`) | wgpu (naga GLSL) | `iTime`, `iResolution`, `iMouse`, `peBand(i)` für Audio |
| Video (mp4, webm, mkv, …) | WebView2 | Hardware-Decoding, Loop, Lautstärke und Tempo pro Wallpaper |
| GIF | WebView2 | |
| Web (HTML) | WebView2 | Wallpaper-Engine-API: `wallpaperPropertyListener`, `wallpaperRegisterAudioListener`, Pause; Lively-API: `livelyPropertyListener`, `livelyAudioListener` |
| URL | WebView2 | beliebige Webseite als Wallpaper |
| WE-Szene (`scene.pkg`) | Vorschaubild/-GIF | das proprietäre Szenenformat wird noch nicht gerendert |
| Programm (.exe) | – | wird aus Sicherheitsgründen **nie** ausgeführt |

Eingebaute Shader: Liquid Glass, Aurora, Audio Spektrum, Matte Waves, Neon Grid.

## Funktionen

- Mehrere Monitore: pro Monitor, klonen oder über alle spannen. Layout-Änderungen und Explorer-Neustarts werden erkannt.
- Windows 11 24H2+ („raised desktop“) und klassischer WorkerW-Modus.
- Auto-Pause bei Vollbild-Anwendungen, optional bei maximierten Fenstern und Akkubetrieb. Pausierte Shader verbrauchen nichts, Videos und Web-Wallpapers werden per JS angehalten (Medien und `requestAnimationFrame`).
- FPS-Limit, Stummschaltung, Lautstärke, Tempo und Einpassmodus pro Wallpaper.
- Audio-reaktiv: WASAPI-Loopback und eine FFT liefern 64 Bänder pro Kanal an Shader und Web-Wallpapers.
- Import per Drag & Drop: Dateien, Ordner, ZIPs (Lively-Pakete, entpackte Wallpaper-Engine-Projekte), URLs, Shader-Code.
- Autostart über den Run-Key von HKCU.

## Externe Stores

Die Seite „Externe Stores“ durchsucht Quellen direkt in der App:

- **Steam Workshop** (Wallpaper Engine, App 431960): Suche und Vorschau für alle. Ist Wallpaper Engine installiert, öffnet „Abonnieren“ die Seite in Steam, und Steam lädt das Item. Ohne Steam-Client lädt SteamCMD (wird bei Bedarf von Valve geladen) mit dem eigenen Steam-Konto; Passwort und Steam-Guard-Code gibt man nur im SteamCMD-Fenster ein. Steam liefert Workshop-Dateien nur an Konten, die Wallpaper Engine besitzen.
- **Wallhaven**: freie Bilder über die öffentliche API, ohne Konto. Bei aktivem Jugendschutz nur jugendfreie Inhalte.

PaperEngine liest Workshop-Inhalte aus allen Steam-Bibliotheken (`libraryfolders.vdf`) und aus dem eigenen SteamCMD-Ordner. Alles, was aus einem Store kommt, durchläuft dieselbe Prüfung wie ein Import.

## Sicherheit („Auto-Virenscan“)

Jedes Wallpaper mit Dateien wird gescannt, bevor es angezeigt wird. Das Ergebnis wird zwischengespeichert und bei geänderten Dateien neu berechnet (Fingerprint aus Pfaden, Größen und Zeitstempeln).

1. **Eigene Regeln:** ausführbare Dateien, getarnte PE-Dateien (z. B. `.exe` als `.jpg`), Dateityp-Mismatch, Symlinks, Unicode-Tricks im Dateinamen (RLO), Krypto-Miner, Node/ActiveX/WScript-Zugriffe, verschleiertes `eval`, Weiterleitungen und Downloads. Kontaktierte Hosts werden aufgelistet.
2. **AMSI:** HTML- und JS-Dateien gehen an die Antimalware Scan Interface, also an den installierten Virenschutz.
3. **Microsoft Defender:** `MpCmdRun.exe -Scan -ScanType 3` auf den Ordner.

Ergebnis: *Sicher*, *Verdächtig* (standardmäßig blockiert, pro Wallpaper freigebbar) oder *Gefährlich* (immer blockiert).
Importe werden in einem Staging-Ordner gescannt; gefährliche landen in `%APPDATA%\PaperEngine\quarantine`. ZIPs sind gegen Zip-Slip und Zip-Bomben geschützt.

Laufzeit-Schutz für Web-Wallpapers: Eine Netzwerk-Sandbox per Content-Security-Policy ist standardmäßig an. Navigation außerhalb des Wallpapers, Pop-ups, Downloads, Dialoge, DevTools und Zwischenablage sind gesperrt.

## Website

`site/` ist die Projektseite (statisches HTML/CSS/JS, WebGL2-Shader). `.github/workflows/pages.yml` veröffentlicht sie über GitHub Pages; Repo-Name und Besitzer stehen in `site/js/config.js`.

## Lizenz

MIT, siehe [LICENSE](LICENSE). `vendor/rust-glass` ist eine angepasste Kopie von [rust-glass](https://github.com/MasterKPG/rust-glass) (MIT/Apache-2.0); die Änderungen sind mit „PaperEngine patch“ markiert.
