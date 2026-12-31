(() => {
  if (window.__eliteNativeFullscreenControls) return;
  const restore = new Map();
  const update = () => {
    const full = document.fullscreenElement;
    for (const [video, hadControls] of restore) {
      if (video !== full) {
        video.controls = hadControls;
        restore.delete(video);
      }
    }
    // Players with their own fullscreen container retain their own controls.
    if (full instanceof HTMLVideoElement && !restore.has(full)) {
      restore.set(full, full.controls);
      full.controls = true;
    }
  };
  window.__eliteNativeFullscreenControls = true;
  document.addEventListener('fullscreenchange', update);
  update();
})();
