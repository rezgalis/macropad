// SPDX-License-Identifier: GPL-3.0-only
// CH552 USB bootloader (v2.3x / v2.4x) over WebUSB.
//
// The command set, key derivation and packet layout are ported from ch55xtool
// (https://github.com/MarsTechHAN/ch552tool, GPL-3.0), which is why this file is GPL-3.0-only.
//
// Packets: cmd, payload length (2 bytes LE), payload; on bulk endpoint 2 both ways.
// Replies: cmd echo, value, payload length (2 bytes LE), payload; payload[0] is the status (0 = OK).

export const BOOTLOADER_FILTER = { vendorId: 0x4348, productId: 0x55e0 };
export const CH552_FLASH_SIZE = 14336; // bytes of program flash; the bootloader sits above it

const CH552_CHIP_ID = 0x52;
const EP = 2;
const PACKET = 64;
const CHUNK = PACKET - 8; // 3 bytes framing + 4 address + 1 padding byte
const TIMEOUT_MS = 5000;

const CMD = {
  detect: 0xa1,
  end: 0xa2,
  setKey: 0xa3,
  erase: 0xa4,
  write: 0xa5,
  verify: 0xa6,
  readConfig: 0xa7,
};

const randomByte = () => crypto.getRandomValues(new Uint8Array(1))[0];

function withTimeout(promise, what) {
  let timer;
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${what}: no answer from the bootloader`)), TIMEOUT_MS);
  });
  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}

export class Ch552 {
  constructor(device, log = () => {}) {
    this.device = device;
    this.log = log;
  }

  async open() {
    await this.device.open();
    if (this.device.configuration === null) await this.device.selectConfiguration(1);
    await this.device.claimInterface(0);
  }

  async close() {
    try {
      await this.device.close();
    } catch {
      // the bootloader may already have reset into the new firmware
    }
  }

  /** Sends one command and returns its reply payload. */
  async command(cmd, payload, name) {
    const packet = new Uint8Array(3 + payload.length);
    packet[0] = cmd;
    packet[1] = payload.length & 0xff;
    packet[2] = payload.length >> 8;
    packet.set(payload, 3);
    await withTimeout(this.device.transferOut(EP, packet), name);
    const result = await withTimeout(this.device.transferIn(EP, PACKET), name);
    const reply = new Uint8Array(result.data.buffer, result.data.byteOffset, result.data.byteLength);
    if (reply.length < 4 || reply[0] !== cmd) throw new Error(`${name}: unexpected reply`);
    const len = reply[2] | (reply[3] << 8);
    return reply.slice(4, 4 + len);
  }

  async expectOk(cmd, payload, name) {
    const reply = await this.command(cmd, payload, name);
    if (reply.length === 0 || reply[0] !== 0) {
      throw new Error(`${name} failed (status 0x${(reply[0] ?? 0xff).toString(16)})`);
    }
  }

  /** Identifies the chip and reads the bootloader version and the ID checksum the key is made from. */
  async identify() {
    const detect = new Uint8Array([CH552_CHIP_ID, 0x11, ...new TextEncoder().encode('MCU ISP & WCH.CN')]);
    const id = await this.command(CMD.detect, detect, 'detect');
    if (id.length < 2) throw new Error('detect: short reply');
    const [chipId, subId] = id;
    if (chipId !== CH552_CHIP_ID) {
      throw new Error(`this is not a CH552 (chip id 0x${chipId.toString(16)}); the firmware is built for CH552`);
    }
    // Fields: 0x01-0x04 config words, 0x08 bootloader version, 0x10 unique ID.
    const cfg = await this.command(CMD.readConfig, new Uint8Array([0x1f, 0x00]), 'read config');
    if (cfg.length < 26) throw new Error('read config: short reply');
    const ver = cfg.slice(14, 18);
    const uid = cfg.slice(18, 26);
    this.chipId = chipId;
    this.bootloader = `${ver[1]}.${ver[2]}${ver[3]}`;
    if (ver[1] < 2 || (ver[1] === 2 && ver[2] < 3)) {
      throw new Error(`bootloader ${this.bootloader} is not supported (needs 2.30 or newer)`);
    }
    const idBytes = subId === 0x11 ? uid.slice(0, 4) : uid;
    this.idChecksum = idBytes.reduce((s, b) => s + b, 0) & 0xff;
    return { chip: 'CH552', bootloader: this.bootloader };
  }

  /** Sends a fresh random key base and derives the 8-byte XOR key the bootloader will expect. */
  async setKey() {
    const n = 30 + Math.floor(Math.random() * 32); // 30..61 bytes, like WCH's own tool
    const base = crypto.getRandomValues(new Uint8Array(n));
    const s = this.idChecksum;
    const key = new Uint8Array(8);
    key[0] = s ^ base[4 * Math.floor(n / 7)];
    key[1] = s ^ base[Math.floor(n / 5)];
    key[2] = s ^ base[Math.floor(n / 7)];
    key[3] = s ^ base[6 * Math.floor(n / 7)];
    key[4] = s ^ base[3 * Math.floor(n / 7)];
    key[5] = s ^ base[3 * Math.floor(n / 5)];
    key[6] = s ^ base[5 * Math.floor(n / 7)];
    key[7] = (this.chipId + key[0]) & 0xff;
    await this.expectOk(CMD.setKey, base, 'set key');
    this.key = key;
  }

  async erase() {
    const pages = CH552_FLASH_SIZE >> 10; // 1 KB pages
    await this.expectOk(CMD.erase, new Uint8Array([pages, 0, 0, 0]), 'erase');
  }

  /** Writes (or verifies) `image` from address 0 in 56-byte chunks; the last one is padded to 8 bytes. */
  async stream(cmd, name, image, onProgress) {
    for (let addr = 0; addr < image.length; addr += CHUNK) {
      const data = image.slice(addr, addr + CHUNK);
      const len = Math.ceil(data.length / 8) * 8;
      const payload = new Uint8Array(5 + len);
      payload[0] = addr & 0xff;
      payload[1] = (addr >> 8) & 0xff;
      payload[4] = randomByte();
      for (let i = 0; i < len; i++) payload[5 + i] = (data[i] ?? 0) ^ this.key[i & 7];
      await this.expectOk(cmd, payload, `${name} at 0x${addr.toString(16)}`);
      onProgress?.(Math.min(addr + CHUNK, image.length), image.length);
    }
  }

  async flash(image, onProgress) {
    if (image.length > CH552_FLASH_SIZE) throw new Error(`firmware is ${image.length} bytes; the CH552 holds ${CH552_FLASH_SIZE}`);
    const info = await this.identify();
    this.log(`Found ${info.chip}, bootloader ${info.bootloader}`);
    this.log('Erasing…');
    await this.erase();
    await this.setKey();
    this.log(`Writing ${image.length} bytes…`);
    await this.stream(CMD.write, 'write', image, (d, t) => onProgress?.('write', d, t));
    await this.setKey();
    this.log('Verifying…');
    await this.stream(CMD.verify, 'verify', image, (d, t) => onProgress?.('verify', d, t));
    this.log('Starting the new firmware');
    try {
      await this.command(CMD.end, new Uint8Array([0x01]), 'run');
    } catch {
      // the chip resets straight away and may not answer
    }
  }
}
