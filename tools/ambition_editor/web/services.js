// Links to another tool's own server. Clicking one asks this editor's server to
// start it when it is not running; nothing starts with the editor itself.
// Offline (file://) the link opens the tool's port as it is.
(() => {
  const toolUrl = (port) => `${location.protocol === "file:" ? "http:" : location.protocol}//${location.hostname || "localhost"}:${port}/`;
  const describe = (s) => s.error ? s.error
    : (s.running ? `${s.title} is running` : `${s.title}: click to start it (${s.command})`)
      + (s.data_built ? ` · data built ${s.data_built.replace("T", " ")}` : " · no exported data");

  async function state(name) {
    const response = await fetch(`/api/services/${name}`, { cache: "no-store" });
    if (!response.ok) throw new Error(`${response.status}`);
    return response.json();
  }

  for (const link of document.querySelectorAll("[data-service]")) {
    const name = link.dataset.service;
    if (location.protocol === "file:") continue;
    state(name).then((s) => {
      link.href = toolUrl(s.port);
      link.title = describe(s);
      link.classList.toggle("service-off", !s.running);
    }).catch(() => {});
    link.addEventListener("click", async (event) => {
      event.preventDefault();
      // Open the tab during the click: a tab opened after an await is a blocked pop-up.
      const tab = window.open("", "_blank");
      const say = (text) => { if (tab) tab.document.body.innerHTML = `<pre style="font:14px system-ui;white-space:pre-wrap">${text.replace(/[&<]/g, (c) => c === "&" ? "&amp;" : "&lt;")}</pre>`; };
      try {
        let s = await state(name);
        if (!s.running) {
          say(`Starting the ${s.title}: exporting the current cast from the game first, a few seconds…`);
          const response = await fetch(`/api/services/${name}/start`, {
            method: "POST", headers: { "Content-Type": "application/json" }, body: "{}" });
          s = await response.json();
        }
        link.title = describe(s);
        link.classList.toggle("service-off", !s.running);
        if (s.error) return say(s.error);
        if (tab) tab.location = toolUrl(s.port); else location.href = toolUrl(s.port);
      } catch (error) {
        say(`Could not reach the editor server: ${error.message}`);
      }
    });
  }
})();
