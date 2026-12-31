(() => {
  if (window.__elitePlayer) return;
  const video = () => {
    const full = document.fullscreenElement;
    if (full instanceof HTMLVideoElement) return full;
    const candidates = Array.from((full || document).querySelectorAll('video'));
    return candidates.find(v => !v.paused && v.readyState > 1) ||
      candidates[0] || document.querySelector('video');
  };
  const player = () => video()?.closest('.html5-video-player, #movie_player') ||
    document.querySelector('#movie_player, .html5-video-player');
  const native = selector => player()?.querySelector(selector);
  const captions = () => native('.ytp-subtitles-button');
  const youtube = () => !!player();
  let lastMove = 0;
  const activity = () => {
    const now = performance.now();
    if (now - lastMove > 200) {
      lastMove = now;
      window.__eliteFullscreenActivity?.();
    }
  };
  document.addEventListener('pointermove', activity, true);
  document.addEventListener('pointerdown', activity, true);
  window.__elitePlayer = {
    state() {
      const v = video(), c = captions(), tracks = v?.textTracks;
      return [
        Number.isFinite(v?.currentTime) ? v.currentTime : 0,
        Number.isFinite(v?.duration) ? v.duration : 0,
        v ? v.paused : true, v ? v.muted : false,
        !!c || !!tracks?.length, c ? c.getAttribute('aria-pressed') === 'true' :
          !!tracks && Array.from(tracks).some(t => t.mode === 'showing'),
        youtube(), !!native('.ytp-settings-button'), v?.playbackRate || 1,
        !!native('.ytp-remote-button')
      ];
    },
    action(action, value) {
      const v = video();
      if (action === 'play' && v) { if (v.paused) v.play().catch(() => {}); else v.pause(); }
      if (action === 'mute' && v) v.muted = !v.muted;
      if (action === 'seek' && v && Number.isFinite(v.duration) && v.duration > 0)
        v.currentTime = Math.max(0, Math.min(v.duration, value / 1000 * v.duration));
      if (action === 'captions') {
        const c = captions();
        if (c) c.click();
        else if (v?.textTracks?.length) {
          const showing = Array.from(v.textTracks).some(t => t.mode === 'showing');
          Array.from(v.textTracks).forEach((t, i) => { t.mode = !showing && i === 0 ? 'showing' : 'disabled'; });
        }
      }
      if (action === 'settings') native('.ytp-settings-button')?.click();
      if (action === 'cast') native('.ytp-remote-button')?.click();
      if (action === 'speed' && v && [0.5, 0.75, 1, 1.25, 1.5, 2].includes(value)) v.playbackRate = value;
      if (action === 'exit' && document.fullscreenElement) document.exitFullscreen().catch(() => {});
      if (action === 'cinema' && document.fullscreenElement) {
        document.addEventListener('fullscreenchange', () => {
          if (!document.fullscreenElement && !document.querySelector('ytd-watch-flexy[theater]'))
            native('.ytp-size-button')?.click();
        }, { once: true });
        document.exitFullscreen().catch(() => {});
      }
    }
  };
})();
