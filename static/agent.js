/* Copy the server-rendered Markdown; raw/download links work without JavaScript. */
(() => {
  'use strict';

  const button = document.getElementById('agent-copy');
  const markdown = document.getElementById('agent-markdown');
  const status = document.getElementById('agent-copy-status');
  if (!button || !markdown || !status) return;

  button.hidden = false;
  button.addEventListener('click', async () => {
    button.disabled = true;
    status.textContent = 'Copying Markdown…';
    try {
      await navigator.clipboard.writeText(markdown.textContent);
      status.textContent = 'Markdown copied.';
    } catch {
      const selection = window.getSelection();
      if (selection) {
        const range = document.createRange();
        range.selectNodeContents(markdown);
        selection.removeAllRanges();
        selection.addRange(range);
        status.textContent = 'Copy was blocked. Markdown selected; use your device’s copy command, or download the .md file.';
      } else {
        status.textContent = 'Copy was blocked. Use Download .md or View raw Markdown instead.';
      }
    } finally {
      button.disabled = false;
    }
  });
})();
