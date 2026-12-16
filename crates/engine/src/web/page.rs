//! Generated HTML and JS: the video/image player page and the init script
//! with the Wallpaper Engine / Lively APIs.

use paperengine_core::model::WallpaperKind;

use super::WebOptions;
use super::protocol::percent_encode_path;

pub(super) fn player_html(kind: WallpaperKind, entry: &str, o: &WebOptions) -> String {
    let src = format!("/{}", percent_encode_path(&entry.replace('\\', "/")));
    let fit = o.fit.css();
    let body = match kind {
        WallpaperKind::Video => format!(
            r#"<video id="v" src="{src}" autoplay loop playsinline {muted}></video>
<script>
const v = document.getElementById('v');
v.volume = {vol}; v.playbackRate = {speed};
v.addEventListener('loadeddata', () => v.play().catch(() => {{ v.muted = true; v.play(); }}));
</script>"#,
            muted = if o.muted { "muted" } else { "" },
            vol = o.volume.clamp(0.0, 1.0),
            speed = o.speed.clamp(0.1, 4.0),
        ),
        _ => format!(r#"<img id="v" src="{src}">"#),
    };
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><style>
html,body{{margin:0;height:100%;background:#000;overflow:hidden}}
#v{{width:100%;height:100%;object-fit:{fit};display:block}}
</style></head><body>{body}</body></html>"#
    )
}

/// JS injected into every page before its own scripts run.
pub(super) fn init_script(o: &WebOptions) -> String {
    format!(
        r#"(() => {{
  const raf = window.requestAnimationFrame.bind(window);
  let paused = false; const queue = [];
  window.requestAnimationFrame = (cb) => paused ? (queue.push(cb), 0) : raf(cb);
  const audioCbs = [];
  window.wallpaperRegisterAudioListener = (cb) => {{ audioCbs.push(cb); window.__pe_wantsAudio = true; }};
  for (const n of ['wallpaperRegisterMediaStatusListener','wallpaperRegisterMediaPropertiesListener',
      'wallpaperRegisterMediaThumbnailListener','wallpaperRegisterMediaPlaybackListener',
      'wallpaperRegisterMediaTimelineListener','wallpaperRequestRandomFileForProperty']) {{
    if (!window[n]) window[n] = () => {{}};
  }}
  window.__pe_audio = (arr) => {{
    for (const cb of audioCbs) {{ try {{ cb(arr); }} catch (e) {{}} }}
    if (typeof window.livelyAudioListener === 'function') {{ try {{ window.livelyAudioListener(arr); }} catch (e) {{}} }}
  }};
  window.__pe_setPaused = (p) => {{
    paused = p;
    document.querySelectorAll('video,audio').forEach(m => {{ if (p) m.pause(); else m.play().catch(() => {{}}); }});
    if (!p) queue.splice(0).forEach(cb => raf(cb));
    const l = window.wallpaperPropertyListener;
    if (l && typeof l.setPaused === 'function') {{ try {{ l.setPaused(p); }} catch (e) {{}} }}
  }};
  window.__pe_setVolume = (v, muted) => {{
    document.querySelectorAll('video,audio').forEach(m => {{ m.volume = v; m.muted = muted; }});
  }};
  const props = {props};
  const fps = {fps};
  const apply = () => {{
    const l = window.wallpaperPropertyListener;
    if (l) {{
      try {{ if (l.applyGeneralProperties) l.applyGeneralProperties({{ fps }}); }} catch (e) {{ console.error(e); }}
      try {{ if (l.applyUserProperties) l.applyUserProperties(props); }} catch (e) {{ console.error(e); }}
    }}
    if (typeof window.livelyPropertyListener === 'function') {{
      for (const k in props) {{ try {{ window.livelyPropertyListener(k, props[k].value); }} catch (e) {{}} }}
    }}
  }};
  window.__pe_applyProps = apply;
  window.addEventListener('load', () => setTimeout(apply, 50));
  // Wallpapers must never open dialogs.
  window.alert = () => {{}}; window.confirm = () => false; window.prompt = () => null;
}})();"#,
        props = o.properties,
        fps = o.fps,
    )
}
