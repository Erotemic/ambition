#!/usr/bin/env node
// Measure real HTTP traffic and keep screenshots from a browser session.
const fs = require('node:fs/promises');
const path = require('node:path');
const os = require('node:os');
const { chromium } = require('playwright');

async function main() {
  const [url, output, ...flags] = process.argv.slice(2);
  const launcher = flags.includes("--launcher");
  if (!url || !output) throw new Error('Usage: node scripts/measure/measure_web.cjs URL OUTPUT_DIRECTORY [--launcher]');
  await fs.mkdir(output, { recursive: true });
  const profile = await fs.mkdtemp(path.join(os.tmpdir(), 'ambition-web-'));
  const context = await chromium.launchPersistentContext(profile, {
    viewport: { width: 1024, height: 576 },
    executablePath: process.env.AMBITION_BROWSER || undefined,
    args: process.env.AMBITION_SOFTWARE_GPU ? ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : [],
  });
  const page = context.pages()[0] || await context.newPage();
  await page.addInitScript(() => {
    window.__webLongTasks = [];
    new PerformanceObserver(list => {
      window.__webLongTasks.push(...list.getEntries().map(entry => ({
        start_ms: entry.startTime, duration_ms: entry.duration,
      })));
    }).observe({ type: 'longtask', buffered: true });
    for (const name of ['instantiate', 'instantiateStreaming']) {
      const original = WebAssembly[name];
      WebAssembly[name] = async (...args) => {
        const result = await original(...args);
        const instance = result.instance || result;
        if (instance.exports.memory) window.__measuredWasmMemory = instance.exports.memory;
        return result;
      };
    }
  });
  const session = await context.newCDPSession(page);
  await session.send('Network.enable');
  const requests = new Map();
  const errors = [];
  const messages = [];
  let visit = 'cold';
  const timings = {};
  session.on('Network.responseReceived', ({ requestId, response }) => requests.set(requestId, {
    visit, url: response.url, status: response.status, mime_type: response.mimeType,
    cached: response.fromDiskCache || false,
    content_encoding: response.headers["Content-Encoding"] || response.headers["content-encoding"] || null,
  }));
  session.on('Network.loadingFinished', ({ requestId, encodedDataLength }) => {
    if (requests.has(requestId)) requests.get(requestId).transfer_bytes = encodedDataLength;
  });
  session.on('Network.loadingFailed', event => errors.push({ visit, network: event.errorText }));
  page.on('pageerror', error => errors.push({ visit, error: String(error) }));
  let sceneReady = false;
  let enteredGame = false;
  page.on('console', message => {
    const text = message.text();
    messages.push({ visit, type: message.type(), text });
    if (text.includes('[first-room-art]')) enteredGame = true;
    if (text.includes('[first-room-cover] revealed')) sceneReady = true;
    if (launcher && /slice: no sheet|draws as a placeholder|Quitting the application due to/.test(text)) {
      errors.push({ visit, error: text });
    }
  });
  try {
    for (const name of ['cold', 'warm']) {
      visit = name;
      sceneReady = false;
      enteredGame = false;
      await page.goto(url, { waitUntil: 'commit', timeout: 180000 });
      await page.waitForFunction(() => {
        const canvas = document.getElementById('bevy');
        return canvas?.width > 0 && canvas?.height > 0;
      }, null, { timeout: 180000 });
      timings[name] = await page.evaluate(() => ({
        canvas_ms: performance.getEntriesByName('mary-o-canvas-start')[0]?.startTime || performance.now(),
      }));
      await page.locator('#bevy').click();
      const deadline = Date.now() + 180000;
      let nextPress = 0;
      while (!sceneReady && Date.now() < deadline && !errors.some(e => e.error)) {
        // A launch request before the title is ready has no effect.
        if (launcher && !enteredGame && Date.now() >= nextPress) {
          await page.keyboard.press('Enter', { delay: 200 });
          nextPress = Date.now() + 4000;
        }
        await page.waitForTimeout(25);
      }
      if (!sceneReady) throw new Error('The first room did not become ready');
      timings[name].ready_ms = await page.evaluate(() => performance.now());
      await page.waitForTimeout(launcher ? 3000 : 500);
      Object.assign(timings[name], await page.evaluate(() => ({
        capture_ms: performance.now(),
        download_ms: performance.getEntriesByName('mary-o-download-ready')[0]?.startTime || null,
        long_tasks: window.__webLongTasks,
        max_long_task_ms: Math.max(0, ...window.__webLongTasks.map(task => task.duration_ms)),
        wasm_memory_bytes: window.__measuredWasmMemory?.buffer.byteLength || null,
        js_heap_bytes: performance.memory?.usedJSHeapSize || null,
      })));
      await page.screenshot({ path: path.join(output, `${name}.png`) });
      if (name === 'cold') {
        await page.keyboard.down('ArrowRight');
        await page.keyboard.down('z');
        await page.waitForTimeout(250);
        await page.keyboard.up('z');
        await page.keyboard.up('ArrowRight');
        await page.screenshot({ path: path.join(output, 'after-input.png') });
      }
    }
  } finally {
    const resources = [...requests.values()];
    const report = {
      url, user_agent: await page.evaluate(() => navigator.userAgent).catch(() => ''),
      software_gpu: !!process.env.AMBITION_SOFTWARE_GPU,
      cache: 'Fresh temporary persistent Chromium profile; both visits use the same profile',
      visits: Object.fromEntries(['cold', 'warm'].map(name => [name, {
        ...timings[name],
        transfer_bytes: resources.filter(r => r.visit === name).reduce((sum, r) => sum + (r.transfer_bytes || 0), 0),
        requests: resources.filter(r => r.visit === name).length,
        http_errors: resources.filter(r => r.visit === name && r.status >= 400).length,
      }])),
      resources, errors,
    };
    await fs.writeFile(path.join(output, 'network.json'), JSON.stringify(report, null, 2) + '\n');
    await fs.writeFile(path.join(output, 'console.json'), JSON.stringify(messages, null, 2) + '\n');
    console.log(JSON.stringify(report.visits, null, 2));
    await context.close();
    await fs.rm(profile, { recursive: true, force: true });
    if (launcher && resources.some(r => r.status >= 400)) {
      throw new Error(`The launcher or game requested missing files. See ${output}/network.json`);
    }
    if (errors.length) throw new Error(`${errors.length} browser errors; see ${output}/network.json`);
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
