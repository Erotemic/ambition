(function () {
    const Orig = window.AudioContext || window.webkitAudioContext;
    const tracked = [];
    let panel, message, buttons;
    let started, action = 0;
    function createPanel() {
        panel = document.createElement("section");
        panel.style.cssText = "position:fixed;z-index:1000;bottom:10%;left:50%;transform:translateX(-50%);background:#151627;color:white;padding:1rem;border-radius:8px;text-align:center;font:16px system-ui;width:min(85vw,26rem)";
        message = document.createElement("div");
        message.setAttribute("role", "status");
        buttons = document.createElement("div");
        for (const [label, code] of [["Retry sound", 2], ["Continue muted", 4]]) {
            const button = document.createElement("button");
            button.textContent = label;
            button.style.cssText = "font:inherit;padding:0.65rem;margin:.5rem .25rem 0";
            button.onclick = () => {
                action = code;
                started = performance.now();
                document.querySelector("canvas")?.focus();
            };
            buttons.append(button);
        }
        panel.append(message, buttons);
        document.body.append(panel);
    }

    // The host reports outstanding loads once per frame. Only the browser
    // can confirm that the audio device has started.
    window.ambitionAudioStatus = (waiting, bank, music, failed) => {
        const running = tracked.some(ctx => ctx.state === "running");
        const result = (running ? 1 : 0) | action;
        action = 0;
        if (!waiting || (running && !bank && !music)) {
            if (panel) panel.hidden = true;
            started = undefined;
            return result;
        }
        if (!panel) createPanel();
        panel.hidden = false;
        started ??= performance.now();
        const timedOut = performance.now() - started >= 8000;
        const pending = [bank && "effects", music && "music", !running && "audio device"].filter(Boolean);
        const text = failed || !Orig ? "Sound unavailable." :
            timedOut ? "Still waiting for " + pending.join(", ") + "." :
            !running ? "Tap or press a key to enable sound." :
            "Loading " + pending.join(" and ") + "…";
        if (message.textContent !== text) message.textContent = text;
        buttons.hidden = !failed && !!Orig && !timedOut;
        return result;
    };

    if (!Orig) {
        console.warn("[ambition-audio] no AudioContext on this browser; audio will be silent");
        return;
    }
    const Patched = function (...args) {
        const ctx = new Orig(...args);
        tracked.push(ctx);
        console.info(
            "[ambition-audio] AudioContext created (state=" + ctx.state +
            ", sampleRate=" + ctx.sampleRate + "). " +
            (ctx.state === "suspended"
                ? "Waiting for first user gesture to resume."
                : "Already running.")
        );
        return ctx;
    };
    Patched.prototype = Orig.prototype;
    window.AudioContext = Patched;
    if (window.webkitAudioContext) {
        window.webkitAudioContext = Patched;
    }

    const status = () =>
        tracked.map((c) => c.state).join(", ") || "<none>";

    const resumeAll = (evtType) => {
        if (tracked.length === 0) {
            return;
        }
        let attempted = 0;
        for (const ctx of tracked) {
            if (ctx.state === "suspended") {
                attempted++;
                ctx.resume()
                    .then(() =>
                        console.info(
                            "[ambition-audio] resume() succeeded via " + evtType +
                            " (now state=" + ctx.state + ")"
                        )
                    )
                    .catch((err) =>
                        console.warn(
                            "[ambition-audio] resume() failed via " + evtType + ":",
                            err
                        )
                    );
            }
        }
        if (attempted > 0) {
            console.info(
                "[ambition-audio] attempted resume on " + attempted +
                " suspended context(s); current states=[" + status() + "]"
            );
        }
    };

    const events = ["pointerdown", "keydown", "touchstart", "click"];
    for (const evt of events) {
        document.addEventListener(evt, () => resumeAll(evt), {
            capture: true,
            passive: true,
        });
    }
    console.info(
        "[ambition-audio] AudioContext unlock hook installed (listeners: " +
        events.join(", ") + ")"
    );
})();
