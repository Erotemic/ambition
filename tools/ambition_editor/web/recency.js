(function () {
  "use strict";
  const esc = value => String(value ?? "").replace(/[&<>"']/g, c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"})[c]);
  const value = row => Number.isFinite(row?.modified?.at) ? row.modified.at : null;
  function newest(a, b) {
    const left = value(a), right = value(b);
    if (left === null || right === null) return (left === null) - (right === null);
    return right - left;
  }
  function date(row) {
    const at = value(row);
    if (at === null) return "Unknown";
    const iso = new Date(at * 1000).toISOString();
    return `<time datetime="${iso}" title="${esc(row.modified.source)} · ${iso}">${iso.slice(0, 10)}</time>`;
  }
  window.ArtRecency = {value, newest, date};
})();
