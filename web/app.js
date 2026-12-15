// SPDX-License-Identifier: GPL-3.0-or-later
import { BOOTLOADER_FILTER, CH552_FLASH_SIZE, Ch552 } from './flasher.js';
import { parseIntelHex } from './ihex.js';

const $ = (id) => document.getElementById(id);
const logEl = $('log');
const progress = $('progress');
const button = $('flash');

let image = null; // Uint8Array from address 0
let busy = false;

function log(line) {
  logEl.textContent += `${line}\n`;
  logEl.scrollTop = logEl.scrollHeight;
}

function choose(bytes, label) {
  image = bytes;
  $('chosen').textContent = `${label}: ${bytes.length} bytes`;
  button.disabled = busy || !navigator.usb;
}

async function loadVariant(v) {
  try {
    const res = await fetch(`firmware/${v.file}`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    choose(parseIntelHex(await res.text(), CH552_FLASH_SIZE), v.file);
  } catch (e) {
    image = null;
    button.disabled = true;
    $('chosen').textContent = `Cannot load ${v.file}: ${e.message}`;
  }
}

async function loadManifest() {
  const box = $('variants');
  try {
    const res = await fetch('firmware/manifest.json', { cache: 'no-cache' });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const manifest = await res.json();
    box.insertAdjacentHTML('beforebegin', `<p class="muted">Release ${manifest.version}</p>`);
    for (const [i, v] of manifest.variants.entries()) {
      const label = document.createElement('label');
      const input = Object.assign(document.createElement('input'), { type: 'radio', name: 'variant' });
      input.addEventListener('change', () => loadVariant(v));
      label.append(input, v.label);
      box.append(label);
      if (i === 0) {
        input.checked = true;
        loadVariant(v);
      }
    }
  } catch {
    box.innerHTML = '<p class="muted">No release firmware on this page (local copy?). Choose a .hex file below.</p>';
  }
}

$('hexfile').addEventListener('change', async (e) => {
  const file = e.target.files[0];
  if (!file) return;
  for (const r of document.querySelectorAll('input[name=variant]')) r.checked = false;
  try {
    choose(parseIntelHex(await file.text(), CH552_FLASH_SIZE), file.name);
  } catch (err) {
    image = null;
    button.disabled = true;
    $('chosen').textContent = `${file.name}: ${err.message}`;
  }
});

async function pickDevice() {
  // A bootloader this page was allowed to use before and that is plugged in right now needs no chooser.
  const known = (await navigator.usb.getDevices()).find(
    (d) => d.vendorId === BOOTLOADER_FILTER.vendorId && d.productId === BOOTLOADER_FILTER.productId,
  );
  return known ?? navigator.usb.requestDevice({ filters: [BOOTLOADER_FILTER] });
}

button.addEventListener('click', async () => {
  if (!image || busy) return;
  busy = true;
  button.disabled = true;
  logEl.textContent = '';
  progress.hidden = false;
  progress.value = 0;
  let chip;
  try {
    const device = await pickDevice();
    chip = new Ch552(device, log);
    await chip.open();
    await chip.flash(image, (phase, done, total) => {
      progress.value = (phase === 'write' ? done : total + done) / (2 * total);
    });
    progress.value = 1;
    log('Done. The pad restarts with the new firmware; the Macropad app picks it up by itself.');
  } catch (e) {
    if (e.name === 'NotFoundError') {
      log('No device chosen. Put the pad in bootloader mode and try again.');
    } else if (e.name === 'SecurityError' || /access denied|Unable to claim/i.test(e.message)) {
      log(`${e.message}\nThe operating system did not let the browser open the bootloader: see Drivers below.`);
    } else {
      log(`Error: ${e.message}\nUnplug the pad, put it in bootloader mode again and retry.`);
    }
  } finally {
    await chip?.close();
    busy = false;
    button.disabled = !image;
  }
});

if (!navigator.usb) {
  $('unsupported').hidden = false;
}
loadManifest();
