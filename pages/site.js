for (const film of document.querySelectorAll('.film')) {
  const video = film.querySelector('video');
  const toggle = film.querySelector('button');
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let wanted = !reduced;
  let visible = false;
  const update = () => {
    toggle.textContent = wanted ? 'Pause' : 'Play';
    if (wanted && visible) video.play().catch(() => {});
    else video.pause();
  };
  toggle.hidden = false;
  toggle.addEventListener('click', () => { wanted = !wanted; update(); });
  // The film only runs while it can be seen.
  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; update(); }, { threshold: 0.25 }).observe(video);
  update();
}

for (const block of document.querySelectorAll('.code')) {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'copy';
  button.textContent = 'Copy';
  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(block.querySelector('code').textContent);
      button.textContent = 'Copied';
    } catch {
      button.textContent = 'Select it instead';
    }
    setTimeout(() => { button.textContent = 'Copy'; }, 1800);
  });
  block.append(button);
}
