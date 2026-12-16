// English is written in index.html. German lives here and is swapped in on demand.
// The choice is remembered in localStorage; ?lang=de / ?lang=en override it.
(function () {
  "use strict";

  var DE = {
    title: "PaperEngine – Live-Wallpaper für Windows",
    desc: "PaperEngine spielt Shader, Videos und Webseiten als Desktop-Hintergrund ab. Komplett in Rust, mit eingebautem Virenscan. Kostenlos und quelloffen.",
    a_top: "PaperEngine, zum Anfang",
    a_pages: "Seiten",
    a_short: "Kurz gesagt",
    a_style: "Darstellung wählen",
    a_stage: "Schematische Darstellung der Oberfläche",
    a_duo: "Audio und Auto-Pause",
    a_proj: "Projekt",
    nav1: "Formate",
    nav2: "Oberfläche",
    nav3: "Sicherheit",
    nav4: "Import",
    nav_dl: "Laden",
    h1: "Bewegte Wallpaper.<br>Ruhiger Rechner.",
    lede: "PaperEngine spielt Shader, Videos und Webseiten als Desktop-Hintergrund ab. Geschrieben in Rust, mit eingebautem Virenscan, kostenlos und quelloffen.",
    cta1: "Für Windows laden",
    cta2: "Quellcode ansehen",
    meta: "Windows 10 und 11 · DirectX 12 · WebView2 · MIT-Lizenz",
    stmt: "<strong>Shader laufen direkt auf der GPU, über wgpu und DirectX 12.</strong> Ein Standbild kostet im Ruhezustand keine Rechenzeit. Und sobald ein Spiel im Vollbild startet, hält das Wallpaper an.",
    f_h: "Was ein Wallpaper sein kann.",
    f_p: "Native Formate rendert PaperEngine selbst. Video und Web laufen in WebView2, abgeschottet vom Rest des Systems.",
    f1n: "Bild",
    f1: "PNG, JPG, WebP und BMP. Wird nur neu gezeichnet, wenn sich etwas ändert.",
    f2: "WGSL mit Auflösung, Zeit, Maus und Audio-Spektrum als Uniforms.",
    f3: "GLSL mit <code>mainImage</code>, <code>iTime</code> und <code>iMouse</code>, übersetzt mit naga.",
    f4: "MP4, WebM, MKV und mehr. Hardware-Decoding, Lautstärke und Tempo pro Wallpaper.",
    f5: "Animiert, in Schleife, mit wählbarem Einpassmodus.",
    f6: "Versteht die Property- und Audio-APIs von Wallpaper Engine und Lively.",
    f7: "Eine beliebige Webseite als Hintergrund.",
    ui_h: "Wie immer du es magst.",
    ui_p: "Glas, durch das dein Wallpaper scheint, oder ruhig in Matt Weiß und Matt Schwarz. Umstellen kannst du das jederzeit in den Einstellungen.",
    ui_w: "Matt Weiß",
    ui_b: "Matt Schwarz",
    m1: "Bibliothek",
    m2: "Monitore",
    m3: "Externe Stores",
    m4: "Einstellungen",
    m5: "Suchen",
    m6: "Audio Spektrum",
    m7: "Eigenes Video",
    mo_h: "Jeder Bildschirm, wie du ihn willst.",
    mo1: "<strong>Pro Monitor</strong>Jeder Bildschirm bekommt ein eigenes Wallpaper.",
    mo2: "<strong>Klonen</strong>Ein Wallpaper, auf allen Bildschirmen gleich.",
    mo3: "<strong>Spannen</strong>Ein Wallpaper über die gesamte Fläche.",
    mo_n: "Layout-Änderungen und Neustarts des Explorers erkennt PaperEngine selbst. Unterstützt den Desktop von Windows 11 24H2 ebenso wie den klassischen WorkerW-Modus.",
    au_h: "Hört mit, was gerade läuft.",
    au_p: "WASAPI-Loopback und eine FFT liefern 64 Bänder pro Kanal an Shader und Web-Wallpapers. In Shadertoy-Code genügt <code>peBand(i)</code>.",
    pa_h: "Hält still, wenn du arbeitest oder spielst.",
    pa_p: "Pausierte Shader verbrauchen nichts. Videos und Web-Wallpapers werden angehalten, samt Medien und <code>requestAnimationFrame</code>.",
    s1: "Vollbild-Anwendung",
    s2: "Akkubetrieb",
    s3: "Maximiertes Fenster",
    s4: "FPS-Limit",
    s_p: "Pausiert",
    s_o: "Pausiert, optional",
    s_w: "Pro Wallpaper",
    se_h: "Geprüft, bevor es läuft.",
    se_p: "Jedes Wallpaper mit Dateien wird gescannt, bevor es angezeigt wird. Ändern sich die Dateien, prüft PaperEngine neu. Programme in Wallpapers werden nie ausgeführt.",
    l1: "<strong>Eigene Regeln</strong>Getarnte Programme, Dateityp-Tricks, Symlinks, Krypto-Miner, verschleiertes <code>eval</code> und Downloads. Kontaktierte Hosts werden aufgelistet.",
    l2: "<strong>AMSI</strong>HTML- und JavaScript-Dateien gehen an den installierten Virenschutz.",
    l3: "<strong>Microsoft Defender</strong>Ein Ordner-Scan des gesamten Wallpapers.",
    l4: "<strong>Netzwerk-Sandbox</strong>Web-Wallpapers laufen standardmäßig ohne Netzwerkzugriff. Pop-ups, Downloads, Dialoge und fremde Navigation sind gesperrt.",
    v1: "Sicher",
    v1d: "Wird angezeigt.",
    v2: "Verdächtig",
    v2d: "Blockiert, einzeln freigebbar.",
    v3: "Gefährlich",
    v3d: "Immer blockiert, in Quarantäne.",
    im_h: "Bringt mit, was du schon hast.",
    im_p: "Bestehende Sammlungen ziehen einfach um. Alles, was hereinkommt, wird zuerst in einem eigenen Ordner geprüft.",
    i1: "Abonnierte Workshop-Items aus allen Steam-Bibliotheken, dazu entpackte Projektordner. Szenen erscheinen vorerst als Vorschaubild.",
    i2: "Lively-Pakete als ZIP, samt Property- und Audio-API.",
    i3: "Dateien, Ordner, ZIPs, URLs und Shader-Code direkt ins Fenster ziehen.",
    i4n: "Externe Stores",
    i4: "Steam Workshop und Wallhaven direkt in der App durchsuchen. Workshop-Items lädt Steam oder SteamCMD mit deinem eigenen Konto, Wallhaven-Bilder kommen ohne Konto. Alles läuft durch dieselbe Prüfung.",
    sp_h: "Rust, von Grund auf.",
    sp1: "Sprache",
    sp1d: "Rust, von der Engine bis zur Oberfläche",
    sp2d: "wgpu auf DirectX 12",
    sp3: "Web und Video",
    sp4: "Architektur",
    sp4d: "Oberfläche und Engine als getrennte Prozesse. Stürzt die Oberfläche ab, läuft das Wallpaper weiter.",
    sp5: "Installation",
    sp5d: "Pro Benutzer, ohne Administratorrechte. Autostart optional.",
    sp6: "Lizenz",
    sp6d: "MIT. Kostenlos und ohne Konto.",
    dl_h: "PaperEngine laden.",
    dl_p: "Kostenlos und quelloffen. Der Installer richtet PaperEngine für dein Benutzerkonto ein, ganz ohne Administratorrechte.",
    dl1: "PaperEngine-Setup.exe laden",
    dl2: "Alle Versionen",
    r1: "Windows 10 oder 11",
    r2: "Grafikkarte mit DirectX 12",
    r3: "WebView2-Runtime, bei Windows 11 vorinstalliert",
    ft: "Wallpaper Engine und Lively Wallpaper sind Projekte ihrer jeweiligen Entwickler. PaperEngine steht in keiner Verbindung zu ihnen.",
    ft1: "Versionen",
    ft2: "Fehler melden",
    ft3: "MIT-Lizenz",
  };

  var root = document.documentElement;
  var slots = [];
  function collect(attr, read, write) {
    document.querySelectorAll("[" + attr + "]").forEach(function (el) {
      slots.push({ key: el.getAttribute(attr), en: read(el), set: write.bind(null, el) });
    });
  }
  collect("data-i18n", function (el) { return el.innerHTML; }, function (el, v) { el.innerHTML = v; });
  collect("data-i18n-aria", function (el) { return el.getAttribute("aria-label"); }, function (el, v) { el.setAttribute("aria-label", v); });
  collect("data-i18n-content", function (el) { return el.getAttribute("content"); }, function (el, v) { el.setAttribute("content", v); });

  var buttons = document.querySelectorAll(".lang button");
  function apply(lang) {
    var de = lang === "de";
    slots.forEach(function (s) { s.set(de && DE[s.key] ? DE[s.key] : s.en); });
    root.lang = de ? "de" : "en";
    buttons.forEach(function (b) {
      b.setAttribute("aria-pressed", b.getAttribute("data-lang") === lang ? "true" : "false");
    });
    root.classList.remove("lang-pending");
  }

  function stored() {
    try {
      return new URLSearchParams(location.search).get("lang") || localStorage.getItem("pe-lang") || "en";
    } catch (e) {
      return "en";
    }
  }

  buttons.forEach(function (b) {
    b.addEventListener("click", function () {
      var lang = b.getAttribute("data-lang");
      try { localStorage.setItem("pe-lang", lang); } catch (e) {}
      apply(lang);
    });
  });

  apply(/^de/.test(stored()) ? "de" : "en");
})();
